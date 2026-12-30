//! Several places awake at once, and the holes between them. The world holds the one the player is in, as ever; the others that are awake
//! lie here, and in every step each is laid, stepped and taken out again, in the order of their names, whichever the player is in. So
//! it is the same run wherever somebody stands.
//!
//! Where nobody is, a place goes on by the same rules with nobody in it: `You` changes places with one who is nowhere, and what became
//! of that one is forgotten. What such a place says is kept in `beyond`, in its own measure, for whoever listens through a hole.
//!
//! A hole is so many tiles of the country's, and a height at which one place ends and the other begins. Whatever has fallen past it, or
//! risen, is handed over at the end of the step, in the order of place, hole and its own place in the list: it leaves the one list and comes
//! into the other, where it is in the world to the grain and as fast as it was. What finds no room goes back where it came from.
//!
//! Bodies, loose pieces and grains go through. What runs comes to the brink, falls as drops and lies where they land; what hangs in the air
//! goes to where there is less of it, up or down as it is light or heavy; a noise is heard on the other side as far as it still reaches.
//!
//! Far from a delver, an empty floor with a running fuse or a roof giving way still takes ordinary steps.
//! Loose bodies finish falling even when the floor clock waits. Air exchange waits for a nearby delver.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::ether::{Grain, Mind};
use crate::land::Soil;
use crate::lie::Lie;
use crate::lost::Lost;
use crate::map::*;
use crate::pack::Out;
use crate::places::{Lifted, PlaceId, You};
use crate::sim::Noise;
use crate::state::*;
use crate::tuning::{DT, EYE_H, ether::GRAINS_MAX, lie::CELLS, links::*, wet::DROP};
use gem_matter::{Stuff, V, bank::runs};
use std::mem::take;

/// The chamber tile beside the last ledge of the gate shaft.
pub(crate) const GATE_EGRESS: (i32, i32) = (-1, 1);

/// A way through from one place down into another: tiles of the country, and the height between them, in cells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hole { pub over: PlaceId, pub under: PlaceId, pub x: i32, pub y: i32, pub w: i32, pub h: i32, pub at: i32 }
impl Hole {
    /// Positive extents describe whole tiles. Negative extents encode the two
    /// fine-grid edges in a single tile, with the old save layout intact.
    pub(crate) fn partial(&self) -> bool { self.w < 0 && self.h < 0 }

    pub(crate) fn fine(over: PlaceId, under: PlaceId, (x, y): (i32, i32), at: i32, [u, v, right, bottom]: [i32; 4]) -> Hole {
        let span = |from: i32, to: i32| -(to * (crate::land::BORE_GRID + 1) + from);
        Hole { over, under, x, y, w: span(u, right), h: span(v, bottom), at }
    }

    pub(crate) fn cells(&self) -> Option<[i32; 4]> {
        if !self.partial() { return None; }
        let grid = crate::land::BORE_GRID;
        let axis = |span: i32| {
            let code = span.checked_neg()?;
            let (lo, hi) = (code % (grid + 1), code / (grid + 1));
            (lo < hi && hi <= grid).then_some((lo, hi))
        };
        let ((u, right), (v, bottom)) = (axis(self.w)?, axis(self.h)?);
        ([u, v, right, bottom] != [0, 0, grid, grid]).then_some([u, v, right, bottom])
    }

    pub fn tiles(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let Hole { x, y, w, h, .. } = *self;
        let (w, h) = if self.partial() { (1, 1) } else { (w, h) };
        (y..y + h).flat_map(move |b| (x..x + w).map(move |a| (a, b)))
    }

    fn bounds(&self) -> [f32; 4] {
        let (x, y) = (self.x as f32, self.y as f32);
        if let Some([u, v, right, bottom]) = self.cells() {
            let width = crate::land::BORE_GRID as f32;
            [x + u as f32 / width, y + v as f32 / width, x + right as f32 / width, y + bottom as f32 / width]
        } else { [x, y, x + self.w as f32, y + self.h as f32] }
    }

    fn has(&self, x: f32, y: f32) -> bool { in_aperture(self.bounds(), x, y, 0.) }
    pub(crate) fn fits_body(&self, x: f32, y: f32, radius: f32) -> bool { !self.partial() || in_aperture(self.bounds(), x, y, radius) }
    fn fits_piece(&self, lie: &Lie, l: &Lost) -> bool {
        if !self.partial() { return true; }
        let plan = gem_matter::plan(l.figure);
        let bounds = self.bounds();
        crate::shards::held(&l.body).all(|i| {
            let slot = &plan.slots[i];
            let V(x, y, _) = l.parts[slot.part as usize].put(slot.at);
            let [x, y, _] = lie.world_of([x, y, 0.]);
            in_aperture(bounds, x, y, plan.grain)
        })
    }
    fn high(&self) -> f32 { self.at as f32 / CELLS as f32 }
    fn middle(&self) -> (f32, f32) {
        let [x, y, right, bottom] = self.bounds();
        ((x + right) * 0.5, (y + bottom) * 0.5)
    }
    /// Which place somebody comes into who is there, goes so fast upwards, and is in `from` now. None: they stay.
    pub(crate) fn leads(&self, from: PlaceId, at: [f32; 3], up: f32) -> Option<PlaceId> {
        if !self.has(at[0], at[1]) { None } else if from == self.over && at[2] < self.high() { Some(self.under) } else if from == self.under && at[2] >= self.high() && up > 0. { Some(self.over) } else { None }
    }
}

fn in_aperture([left, top, right, bottom]: [f32; 4], x: f32, y: f32, by: f32) -> bool {
    x - by >= left && x + by < right && y - by >= top && y + by < bottom
}

impl Links {
    /// Sweep to the shaft plane. A center inside the mouth can still hit its rim.
    pub(crate) fn shaft_pass(&self, from: PlaceId, start: V, end: V, radius: f32) -> Option<(Option<PlaceId>, f32)> {
        let lie = self.lie(from);
        let [x, y, z] = lie.world_of([start.0, start.1, start.2]);
        let [u, v, w] = lie.world_of([end.0, end.1, end.2]);
        self.holes.iter().filter_map(|h| {
            let at = h.high();
            let to = if h.over == from && z >= at && w < at { h.under }
                else if h.under == from && z <= at && w > at { h.over }
                else { return None };
            let t = (at - z) / (w - z);
            let (x, y) = (x + (u - x) * t, y + (v - y) * t);
            h.has(x, y).then(|| (in_aperture(h.bounds(), x, y, radius).then_some(to), t))
        }).min_by(|a, b| a.1.against(&b.1))
    }
}

/// Spread fractional drops over a saved clock without rounding a small outlet down each tick.
fn shaft_drops(per_step: f32, beat: u32, phase: u32) -> usize {
    let rate = (per_step * phase as f32).round() as u32;
    let carry = beat.wrapping_sub(1).wrapping_mul(rate) % phase;
    (rate.saturating_add(carry) / phase) as usize
}

fn stream_shaft_drops(flux: f32, area: f32, beat: u32) -> usize {
    // Preserve the full-mouth cadence. At the smallest fine outlet a brook needs a longer phase.
    let phase = if area < 1. { 16_384 } else { 256 };
    shaft_drops(flux * area, beat, phase)
}

/// One mouth of a fine shaft, expressed in the receiving floor's coordinates.
#[derive(Clone, Copy, Debug)]
pub struct ShaftPort {
    tile: usize,
    roof: bool,
    pub bounds: [f32; 4],
    pub surface: f32,
}
impl ShaftPort {
    pub fn contains(&self, x: f32, y: f32) -> bool { in_aperture(self.bounds, x, y, 0.) }
    pub(crate) fn fits_body(&self, x: f32, y: f32, radius: f32) -> bool { in_aperture(self.bounds, x, y, radius) }
}

/// What a floor made of whoever came to it first, for the first who falls into it.
type First = Option<Box<crate::odd::Odds>>;

#[derive(Clone, Default)]
pub struct Links {
    /// How each place that is awake lies, and the one the player is in: in the order of their names.
    pub lies: Vec<(PlaceId, Lie)>,
    pub holes: Vec<Hole>,
    /// The places that are awake with nobody in them, in the order of their names.
    pub(crate) awake: Vec<Lifted>,
    /// What was heard in them in this step.
    pub beyond: Vec<(PlaceId, Event)>,
    /// Nobody has been under the yard yet. Whoever comes there through the hole begins there what the stair would have begun.
    pub(crate) first: First,
    /// The same of floors further down that nobody has been on.
    pub(crate) firsts: Vec<(PlaceId, crate::odd::Odds)>,
    /// Whether ground that gives way opens onto what is under it: see `breach`.
    pub breaks: bool,
    /// Where the player went out of a place through a hole, last: who was after them there goes the same way.
    went: Vec<(PlaceId, f32, f32)>,
    /// The one place where the player is is being stepped now.
    pub(crate) here: bool, turn: u32, /// The others stood still in the last step.
    pub(crate) still: bool,
}
crate::pack::pack!(Hole { over, under, x, y, w, h, at });
crate::pack::pack!(Links { lies, holes, first, firsts, breaks, went, turn, still } anew { awake: vec![], beyond: vec![], here: false });
impl Floor {
    /// Whether this tile opens to the floor below.
    pub fn floor_hole(&self, tile: usize) -> bool { self.floor_holes.binary_search(&tile).is_ok() }
    /// Whether this tile opens to the floor above.
    pub fn roof_hole(&self, tile: usize) -> bool { self.roof_holes.binary_search(&tile).is_ok() }
    pub fn shaft_port(&self, tile: usize, roof: bool) -> Option<ShaftPort> {
        self.shaft_ports.binary_search_by_key(&(tile, roof), |p| (p.tile, p.roof)).ok().map(|k| self.shaft_ports[k])
    }
}
impl Links {
    /// Before restoring a sleeping floor or walking a hole, check both corners in that floor's measure.
    pub(crate) fn fits(&self, id: PlaceId, floor: &Floor) -> bool {
        if !self.lies.iter().all(|(_, l)| l.bounded()) { return false; }
        let lie = self.lie(id);
        self.holes.iter().all(|h| {
            let extent = if h.cells().is_some() { [1, 1] } else { [h.w, h.h] };
            if h.over == h.under || !extent.into_iter().all(|n| (1..=512).contains(&n))
                || [h.x, h.y, h.at].into_iter().any(|n| n.unsigned_abs() > 1 << 20) { return false; }
            if h.over != id && h.under != id { return true; }
            let (x, y) = lie.under(h.x, h.y);
            floor.inside(x, y) && floor.inside(x + extent[0] - 1, y + extent[1] - 1)
        })
    }
    pub fn on(&self) -> bool { !self.awake.is_empty() }
    /// The country is the origin even before a shaft opens. A floor surveyed later,
    /// or woken from a save, takes its position from the same survey as the holes.
    pub(crate) fn bind_floor(&self, f: &mut Floor) {
        f.rock_lie = if f.is_country() { Some(Lie::LAND) } else { self.lies.iter().find(|l| l.0 == f.place).map(|l| l.1) };
        let lie = self.lie(f.place);
        let tile = |(x, y)| {
            let (x, y) = lie.under(x, y);
            f.inside(x, y).then_some((y * f.w + x) as usize)
        };
        let mut floor: Vec<_> = self.holes.iter().filter(|h| !h.partial() && h.over == f.place).flat_map(Hole::tiles).filter_map(tile).collect();
        let mut roof: Vec<_> = self.holes.iter().filter(|h| !h.partial() && h.under == f.place).flat_map(Hole::tiles).filter_map(tile).collect();
        floor.sort_unstable();
        floor.dedup();
        roof.sort_unstable();
        roof.dedup();
        let mut ports: Vec<_> = self.holes.iter().filter(|h| h.cells().is_some() && (h.over == f.place || h.under == f.place)).filter_map(|h| {
            let tile = tile((h.x, h.y))?;
            let roof = h.under == f.place;
            let [x, y, a, b] = h.bounds();
            let [x, y, z] = lie.local_of([x, y, h.high()]);
            let [a, b, _] = lie.local_of([a, b, h.high()]);
            let surface = z + if roof { OPEN } else { -WELL };
            Some(ShaftPort { tile, roof, bounds: [x, y, a, b], surface })
        }).collect();
        ports.sort_by_key(|p| (p.tile, p.roof));
        (f.floor_holes, f.roof_holes, f.shaft_ports) = (floor, roof, ports);
    }
    pub(crate) fn awakens(&mut self, mut l: Lifted) {
        self.bind_floor(&mut l.floor);
        self.awake.push(l);
        self.awake.sort_by_key(|l| l.floor.place);
    }
    /// As much of it as a place where nobody is has to know, for what is asked there about holes.
    pub(crate) fn known(&self) -> Links { Links { lies: self.lies.clone(), holes: self.holes.clone(), went: self.went.clone(), breaks: self.breaks, ..Default::default() } }
    /// Whether there are others to be stepped, and it is not one of all of them that is.
    pub(crate) fn others(&self) -> bool { self.on() && !self.here }
    /// The middle of a hole of that place, in its own measure: the last that opened.
    pub(crate) fn hole_in(&self, place: PlaceId) -> Option<(f32, f32)> {
        let h = self.holes.iter().rev().find(|h| h.over == place || h.under == place)?;
        let (x, y) = h.middle();
        let c = self.lie(place).local_of([x, y, h.high()]);
        Some((c[0], c[1]))
    }
    /// Whether the floor of a place is open there already.
    pub(crate) fn hole_at(&self, id: PlaceId, x: f32, y: f32) -> bool {
        let at = self.lie(id).world_of([x, y, 0.]);
        self.holes.iter().any(|h| h.over == id && h.has(at[0], at[1]))
    }
    /// Whether a point of a place lies right under a hole: what comes down there is no drip.
    pub(crate) fn over(&self, id: PlaceId, x: f32, y: f32) -> bool {
        if self.holes.is_empty() { return false; }
        let at = self.lie(id).world_of([x, y, 0.]);
        // It spreads a little on the way.
        self.holes.iter().any(|h| h.under == id && in_aperture(h.bounds(), at[0], at[1], -1.))
    }
    /// Whether somebody stands near enough to a hole to notice what is behind it. Where there is none, it is asked for the places' own sake.
    pub(crate) fn near(&self, from: PlaceId, x: f32, y: f32) -> bool {
        let at = self.lie(from).world_of([x, y, 0.]);
        self.holes.is_empty() || self.holes.iter().any(|h| (h.over == from || h.under == from) && { let c = h.middle(); (at[0] - c.0).hypotenuse(at[1] - c.1) < NEAR })
    }
    /// Whether a hole leads from the one to the other: whoever comes that way has seen where they are going.
    pub fn joins(&self, a: PlaceId, b: PlaceId) -> bool { self.holes.iter().any(|h| (h.over, h.under) == (a, b) || (h.under, h.over) == (a, b)) }
    pub fn awake(&self) -> impl Iterator<Item = PlaceId> + '_ { self.awake.iter().map(|l| l.floor.place) }
    pub fn lie(&self, of: PlaceId) -> Lie { self.lies.iter().find(|l| l.0 == of).map_or(Lie::LAND, |l| l.1) }
    /// All there is of the places that are awake, for whoever compares two runs.
    pub(crate) fn told(&self, mut n: impl FnMut(u64)) {
        for l in &self.awake {
            let mut o = Out::default();
            l.put_for_tape(&mut o);
            for b in o.0.chunks(8) { n(b.iter().fold(b.len() as u64, |n, b| n << 8 | *b as u64)); }
        }
    }
}

/// Another place as it is seen through a hole in this one: which, how far it is from a point's measure here to its measure there, where the
/// holes are here (each its corner and its sides, and how high), and whether one looks down into it.
#[derive(Clone, PartialEq, Debug)]
pub struct Sight { pub to: PlaceId, pub by: [f32; 3], pub open: Vec<([f32; 4], f32)>, pub down: bool }

/// What goes through a hole, where it is in the world.
#[derive(Clone)]
pub(crate) enum Through { Body(Box<Mob>), Piece(Box<Lost>), Grain(Grain), /// A thing somebody may pick up and the same body it had before crossing.
    Goods(Box<(Thing, Lost)>), /// Dry granular material offered from specific source cells.
    Heaps(Vec<(u32, Stuff)>), Shaft(crate::arsenal::FlyingShaft, f32) }
/// From where, to where, and what.
#[derive(Clone)]
pub(crate) struct Goes { from: PlaceId, to: PlaceId, what: Through }

impl Through {
    pub(crate) fn goes_by(mut self, by: [f32; 3]) -> Through {
        match &mut self { Through::Body(m) => m.goes_elsewhere(by), Through::Piece(l) => l.goes_by(V(by[0], by[1], by[2])), Through::Grain(g) => *g = g.elsewhere(by), Through::Goods(g) => g.1.goes_by(V(by[0], by[1], by[2])), Through::Heaps(_) => {}, Through::Shaft(s, _) => { let by = V(by[0], by[1], by[2]); s.shot.at = s.shot.at + by; s.before = s.before + by; } }
        self
    }
}
impl Mob {
    /// To where another place has other measures, by so much. What it had on its mind was of the place it has left.
    fn goes_elsewhere(&mut self, by: [f32; 3]) {
        for (x, y) in [(&mut self.x, &mut self.y), (&mut self.px, &mut self.py), (&mut self.stood.0, &mut self.stood.1)] { *x += by[0]; *y += by[1]; }
        self.z += by[2];
        self.pz += by[2];
        (self.tx, self.ty, self.timer, self.rejoin) = (self.x, self.y, 0., Default::default());
        self.wits.forgets_where();
        (self.soul.mark, self.soul.home, self.soul.with, self.soul.aim) = (None, None, None, Default::default());
        for g in &mut self.maw { *g = g.elsewhere(by); }
        if let Some(l) = &mut self.limp { for b in &mut l.limbs { b.at = b.at + V(by[0], by[1], 0.); } }
    }
}
impl Lifted {
    fn loose_needs_step(&self) -> bool { self.lost.iter().any(|b| b.goods_to_settle() || !b.rests && b.t >= 0. && b.goes_free()) }
    fn shaft_drops_falling(&self) -> bool { self.grains.iter().any(Grain::is_shaft_drop) }
    /// Fuses and giving supports need their usual steps even when no one is there.
    fn runs_empty(&self) -> bool { self.supports_giving() || self.fuse_lit() }
    fn fuse_lit(&self) -> bool { self.floor.things.iter().any(crate::tossing::armed_bomb) }
    fn supports_giving(&self) -> bool {
        !self.building.falls.is_empty() || !self.sim.felled.is_empty()
            || self.building.frames.iter().any(|f| !f.still)
            || self.building.spans.iter().any(|f| !f.still || f.bays.iter().any(|b| b.share() > 1.))
    }
}
impl Lost {
    pub(crate) fn goes_by(&mut self, by: V) { self.at = self.at + by; for p in &mut self.parts { p.at = p.at + by; } }
    /// A pickup needs one more step after the body comes to rest.
    fn goods_to_settle(&self) -> bool { self.t >= 0. && self.goods().is_some() }
    /// Whether nothing holds it where it is: no root, no chain, nothing it lies under.
    fn goes_free(&self) -> bool { self.shard.as_ref().is_none_or(|s| s.goes_free()) }
}

/// So far from one place's measure to another's.
pub(crate) fn off(a: &Lie, b: &Lie) -> [f32; 3] { b.local_of(a.world_of([0.; 3])) }

/// Read-only geometry available while an unoccupied floor is stepped in isolation.
#[derive(Clone, Copy, Default)]
pub(crate) struct NearbyFloors<'a> {
    player: Option<&'a Floor>,
    before: &'a [Lifted],
    after: &'a [Lifted],
}
impl<'a> NearbyFloors<'a> {
    pub(crate) fn floor(self, id: PlaceId) -> Option<&'a Floor> {
        self.player.into_iter().chain(self.before.iter().chain(self.after).map(|l| &l.floor)).find(|f| f.place == id)
    }
}

impl World {
    pub fn links(&self) -> &Links { &self.sim.links }

    /// The blast reached these roofs while the lower floors were detached.
    /// Put both sides of any new shaft in the same transaction, without moving the player.
    pub(crate) fn finish_surface_openings(&mut self) {
        let tiles = take(&mut self.sim.surface_openings);
        self.edits_linked_floor(PlaceId::of(0, self.cycle), |w| {
            for tile in tiles { w.open_surface_shaft(tile); }
        });
    }

    /// Edit both mouths of a shaft while the other floors remain available. The remote floor
    /// has no player, but it can survey and commit against the same graph as the occupied floor.
    pub(crate) fn edits_linked_floor(&mut self, place: PlaceId, edit: impl FnOnce(&mut Self)) {
        let from = self.floor.place;
        if from == place { return edit(self); }
        let Some(k) = self.links().awake.iter().position(|l| l.floor.place == place) else { return };
        let swap = |w: &mut Self, k| {
            let mut l = w.sim.links.awake.remove(k);
            l.text.take();
            w.party_turns(l.floor.place);
            w.trades(&mut l);
            w.sim.links.awakens(l);
        };
        let mut you = You::nobody();
        swap(self, k);
        self.you_trades(&mut you);
        edit(self);
        self.you_trades(&mut you);
        let k = self.links().awake.iter().position(|l| l.floor.place == from).expect("the player's floor is still awake");
        swap(self, k);
        self.sim.links.beyond.extend(you.events.into_iter().map(|e| (place, e)));
    }

    /// Does something in the place with this name, which is awake, as if the world were there: with nobody in it, if the player is not.
    pub fn place_within<T>(&mut self, id: PlaceId, f: impl FnOnce(&mut World) -> T) -> Option<T> {
        if id == self.floor.place { return Some(f(self)); }
        let mut links = take(&mut self.sim.links);
        self.sim.links = links.known();
        let k = links.awake.iter().position(|l| l.floor.place == id);
        let mut said = vec![];
        let done = k.map(|k| { let (done, all) = self.goes_into(&mut links.awake[k], |w, _| f(w)); said = all; done });
        // Somebody may be there who hears it.
        if !self.party.alone() { links.beyond.extend(said.into_iter().map(|e| (id, e))); }
        self.sim.links = links;
        self.send_surface_cuts();
        done
    }
    /// The same, with a read-only view of the floor the player is in and the events heard offscreen.
    pub(crate) fn goes_into<T>(&mut self, l: &mut Lifted, f: impl FnOnce(&mut World, &Floor) -> T) -> (T, Vec<Event>) {
        let mut you = You::nobody();
        // It is not as it was written down last.
        l.text = Default::default();
        self.party_turns(l.floor.place);
        self.trades(l);
        self.you_trades(&mut you);
        let done = f(self, &l.floor);
        self.you_trades(&mut you);
        self.party_turns(l.floor.place);
        self.trades(l);
        (done, you.events)
    }

    pub(crate) fn steps_offscreen(&mut self, id: PlaceId, awake: &mut [Lifted], links: &Links, goes: &mut Vec<Goes>, cries: &mut Vec<(PlaceId, Noise)>) -> Vec<Event> {
        let Some(k) = awake.iter().position(|l| l.floor.place == id) else { return vec![] };
        let (before, rest) = awake.split_at_mut(k);
        let (l, after) = rest.split_first_mut().expect("the selected floor is awake");
        let dwell = l.dwell;
        // The hour has gone on while that place stood still.
        if links.still { l.sky.follows(&self.sky); }
        let ((), events) = self.goes_into(l, |w, player| {
            let given = w.party_given(&[Input::default()]);
            w.steps(&given, NearbyFloors { player: Some(player), before, after });
            w.sit(0);
            w.goes_through(links, goes);
            cries.extend(take(&mut w.sim.cries).into_iter().map(|n| (id, n)));
        });
        // Nobody was there to attract the hunters.
        l.dwell = dwell;
        events
    }

    /// A step of every place that is awake.
    pub(crate) fn steps_all(&mut self, given: &crate::party::Given) {
        let (time, mine) = (self.time, self.floor.place);
        self.sim.links.beyond.clear();
        // Where the player stands still, in a menu or on a stair, so does everything.
        let on = self.phase == Phase::Play;
        let near = on && self.links().near(mine, self.player.x, self.player.y);
        let mut all: Vec<PlaceId> = self.links().awake().chain([mine]).collect();
        all.sort_unstable();
        let (mut goes, mut cries) = (vec![], vec![]);
        if on { self.follow_flying_shafts(&mut goes); }
        for id in all {
            self.time = time;
            if id == mine {
                self.sim.links.here = true;
                self.steps(given, NearbyFloors::default());
                self.sim.links.here = false;
                if on && self.floor.place == mine {
                    self.lets_through(&mut goes);
                    if near { cries.extend(take(&mut self.sim.cries).into_iter().map(|n| (id, n))); }
                }
                continue;
            }
            if !on { continue; }
            if !near && !self.runs_empty(id) { self.settle_empty(id, &mut goes); continue; }
            // The player may have come there by a stair in this very step.
            let mut awake = take(&mut self.sim.links.awake);
            let links = take(&mut self.sim.links);
            self.sim.links = links.known();
            let said = self.steps_offscreen(id, &mut awake, &links, &mut goes, &mut cries);
            self.sim.links = links;
            self.sim.links.awake = awake;
            self.send_surface_cuts();
            self.sim.links.beyond.extend(said.into_iter().map(|e| (id, e)));
        }
        if on { (self.time, self.sim.links.still) = (time + DT, !near); }
        goes.append(&mut self.sim.shaft_exits);
        for g in goes { self.gives_over(g); }
        self.cries_through(cries);
        if near { self.air_goes_through(); }
        if on && self.floor.place == mine { self.player_goes_through(); }
    }
    /// Every place but the one that is here, for whoever writes them down.
    pub(crate) fn others_all(&self) -> Vec<std::sync::Arc<Lifted>> { self.asleep.0.iter().cloned().chain(self.links().awake.iter().map(|l| l.clone().into())).collect() }
    /// What is awake goes to sleep, and is found so when somebody comes back. Where nothing stays there is no way back, and no hole either.
    pub(crate) fn links_sleep(&mut self) {
        self.each(World::leave_shafts);
        self.party_gathers();
        let mut links = take(&mut self.sim.links);
        if !self.ways.stays {
            // The yard might still have been awake across a hole when another stair was taken.
            if self.keeps_place(0) { self.asleep.0.extend(links.awake.into_iter().filter(|l| l.depth == 0).map(Into::into)); }
            return;
        }
        self.asleep.0.extend(take(&mut links.awake).into_iter().map(Into::into));
        links.beyond.clear();
        self.sim.links = links;
    }
    /// Pending work survives a stair transition or a reload, even beyond the next shaft.
    pub(crate) fn wake_working_floors(&mut self) {
        let working: Vec<_> = self.asleep.0.iter().filter(|l|
            !l.sim.flying_shafts.is_empty() || l.fuse_lit()
                || self.ways.stays && (l.supports_giving() || l.shaft_drops_falling() || l.lost.iter().any(Lost::goods_to_settle))
        ).map(|l| l.floor.place).collect();
        for id in working {
            if let Some(l) = self.asleep.wakes(id) { self.sim.links.awakens(l); }
        }
    }
    /// Whatever a hole leads to from the place that is here is awake from now on. A hole that leads nowhere any more has fallen in.
    pub(crate) fn links_wake(&mut self) {
        self.wake_working_floors();
        if self.sim.links.holes.is_empty() { return; }
        let here = self.floor.place;
        for h in take(&mut self.sim.links.holes) {
            let to = if h.over == here { h.under } else if h.under == here { h.over } else { self.sim.links.holes.push(h); continue };
            if self.links().awake().any(|p| p == to) { self.sim.links.holes.push(h); continue; }
            if let Some(l) = self.asleep.wakes(to) { self.sim.links.awakens(l); self.sim.links.holes.push(h); continue; }
            let lie = self.links().lie(here);
            if h.over == here && !h.partial() {
                for (x, y) in h.tiles() {
                    let (x, y) = lie.under(x, y);
                    self.floor.ground[(y * self.floor.w + x) as usize] = h.high() + SLAB;
                }
            }
            self.sim.dirty = true;
        }
        let links = self.sim.links.known();
        links.bind_floor(&mut self.floor);
        for l in &mut self.sim.links.awake { links.bind_floor(&mut l.floor); }
    }
    /// The place with this name, if it is awake, changes places with the one that is here; and says how far it is from the one's measure to the other's.
    fn changes_place(&mut self, to: PlaceId) -> Option<[f32; 3]> {
        let from = self.floor.place;
        let by = off(&self.links().lie(from), &self.links().lie(to));
        let mut awake = take(&mut self.sim.links.awake);
        let k = awake.iter().position(|l| l.floor.place == to);
        if let Some(k) = k {
            self.leave_shafts();
            // What is on its way to them arrives.
            self.purse_fills();
            self.grains.retain(|g| g.mind != Mind::Reel);
            awake[k].text = Default::default();
            awake[k].sky.follows(&self.sky);
            self.trades(&mut awake[k]);
            awake.sort_by_key(|l| l.floor.place);
            // Whoever looks for them has to ask again where they are.
            self.sim.player_key = (usize::MAX, 0);
            self.prompt = None;
        }
        self.sim.links.awake = awake;
        k.map(|_| by)
    }
    /// By a stair into a place that is awake: it goes on as it is, and so does the one that is left. Says whether there was one.
    pub(crate) fn walks_over(&mut self, depth: u32) -> bool {
        let from = self.depth;
        if self.changes_place(PlaceId::of(depth, self.cycle)).is_none() { return false; }
        self.sim.links.first = None;
        let (x, y, face) = self.comes_in(from);
        self.sets_down(x, y);
        self.player.face = face;
        if self.first_here() { (self.player.keys, self.player.kits) = (0, crate::tuning::KITS); }
        self.emit(Ev::FloorStart, x, y, depth as f32);
        self.rebuild();
        self.light_up();
        self.write_checkpoint();
        true
    }
    /// What has been heard in the one place is heard in the other, as far as it carries once it has come to the hole and through it.
    pub(crate) fn cries_through(&mut self, cries: Vec<(PlaceId, Noise)>) {
        for (from, n) in cries {
            if n.alarm { continue; }
            for h in self.links().holes.clone() {
                let to = if h.over == from { h.under } else if h.under == from { h.over } else { continue };
                let (at, c) = (self.links().lie(from).world_of([n.x, n.y, 0.]), h.middle());
                let r = n.r - (at[0] - c.0).hypotenuse(at[1] - c.1) - THROUGH;
                if r < 1. { continue; }
                let p = self.links().lie(to).local_of([c.0, c.1, 0.]);
                self.place_within(to, |w| w.sim.noises.push(Noise { x: p[0], y: p[1], r, ..n }));
            }
        }
    }
    /// What was heard behind the holes in this step, as it comes out of them: for whoever listens here.
    pub fn heard_through(&self) -> impl Iterator<Item = Event> + '_ {
        let (from, links) = (self.floor.place, self.links());
        links.holes.iter().filter(move |h| h.over == from || h.under == from).flat_map(move |h| {
            let (to, c) = (if h.over == from { h.under } else { h.over }, h.middle());
            let (there, here) = (links.lie(to).local_of([c.0, c.1, 0.]), links.lie(from).local_of([c.0, c.1, h.high()]));
            let high = here[2] - self.floor.ground_at(here[0], here[1]);
            links.beyond.iter().filter(move |e| e.0 == to && e.1.kind != Ev::Notice && (e.1.x - there[0]).hypotenuse(e.1.y - there[1]) < HEARD).map(move |e| Event { x: here[0], y: here[1], h: high, ..e.1 })
        })
    }
    /// Once every so many steps, as it does from tile to tile.
    pub(crate) fn air_goes_through(&mut self) {
        self.sim.links.turn += 1;
        if self.sim.links.turn < crate::tuning::senses::SMOKE_EVERY { return; }
        self.sim.links.turn = 0;
        for h in self.links().holes.clone() {
            let (a, b, me) = (self.links().lie(h.over), self.links().lie(h.under), self.floor.w);
            let wide = |id: PlaceId| if id == self.floor.place { me } else { self.links().awake.iter().find(|l| l.floor.place == id).map_or(0, |l| l.floor.w) };
            let (wa, wb) = (wide(h.over), wide(h.under));
            let Some(mut up) = self.place_within(h.over, |w| take(&mut w.smoke)) else { continue };
            let [x, y, u, v] = h.bounds();
            let area = if h.partial() { (u - x) * (v - y) } else { 1. };
            self.place_within(h.under, |w| for (x, y) in h.tiles() { let ((x, y), (u, v)) = (a.under(x, y), b.under(x, y)); up.goes_down((y * wa + x) as usize, &mut w.smoke, (v * wb + u) as usize, area); });
            self.place_within(h.over, |w| w.smoke = up);
        }
    }
    pub(crate) fn runs_empty(&self, id: PlaceId) -> bool {
        self.links().awake.iter().find(|l| l.floor.place == id).is_some_and(Lifted::runs_empty)
    }
    /// A loose body may have crossed on the last step, or a watcher may have walked away mid-fall.
    /// The motion itself is the work list, including after a save. Do not trade in a floor at rest.
    pub(crate) fn settle_empty(&mut self, id: PlaceId, goes: &mut Vec<Goes>) {
        let Some(k) = self.links().awake.iter().position(|l| l.floor.place == id) else { return };
        let floor = &self.links().awake[k];
        let (loose, drops) = (floor.loose_needs_step(), floor.shaft_drops_falling());
        if !loose && !drops && !floor.floor.beds.falling() { return; }
        let mut awake = take(&mut self.sim.links.awake);
        let (party, cries) = (take(&mut self.party), take(&mut self.sim.cries));
        // Use the ordinary gravity, contacts and rest tests. Leave the floor clock and all its other systems asleep.
        self.goes_into(&mut awake[k], |w, _| {
            w.beds_fall_only();
            if drops { w.shaft_drops_fall(); }
            if loose { w.lost_step(); w.goods_follow(); }
            if loose || drops {
                let links = take(&mut w.sim.links);
                for h in links.holes.iter().filter(|h| h.over == id || h.under == id) {
                    if loose { w.pieces_through(&links, h, goes); }
                    if drops { w.grains_through(&links, h, goes, Grain::is_shaft_drop); }
                }
                w.sim.links = links;
            }
        });
        (self.party, self.sim.cries, self.sim.links.awake) = (party, cries, awake);
        self.send_surface_cuts();
    }
    /// Matter leaves a floor whenever it steps. Distance only governs the empty floor, sound and air.
    pub(crate) fn lets_through(&mut self, goes: &mut Vec<Goes>) {
        let links = take(&mut self.sim.links);
        self.goes_through(&links, goes);
        self.sim.links = links;
    }
    /// Takes out of the place that is here whatever has gone through a hole of it.
    pub(crate) fn goes_through(&mut self, links: &Links, goes: &mut Vec<Goes>) {
        goes.append(&mut self.sim.shaft_exits);
        let from = self.floor.place;
        let lie = links.lie(from);
        for hole in links.holes.iter().filter(|h| h.over == from || h.under == from) {
            let to = |x: f32, y: f32, z: f32, up: f32| hole.leads(from, lie.world_of([x, y, z]), up);
            let by = |to: PlaceId| off(&lie, &links.lie(to));
            if hole.over == from {
                self.runs_over(hole, &lie);
                self.heaps_over(hole, &lie, goes);
            }
            let mut k = 0;
            while k < self.mobs.len() {
                let m = &self.mobs[k];
                // What flies goes over it. The Crown is too wide for a delver's shaft.
                let [x, y, _] = lie.world_of([m.x, m.y, 0.]);
                let Some(to) = to(m.x, m.y, m.z, m.vz).filter(|_| !m.gone && !m.flies() && !m.rooted()
                    && m.kind != MobKind::Crown && hole.fits_body(x, y, m.girth())) else { k += 1; continue };
                let mut m = self.mobs.remove(k);
                m.goes_elsewhere(by(to));
                goes.push(Goes { from, to, what: Through::Body(m.into()) });
            }
            self.pieces_through(links, hole, goes);
            self.grains_through(links, hole, goes, |_| true);
        }
    }
    fn grains_through(&mut self, links: &Links, hole: &Hole, goes: &mut Vec<Goes>, takes: impl Fn(&Grain) -> bool) {
        let from = self.floor.place;
        let lie = links.lie(from);
        let mut k = 0;
        while k < self.grains.len() {
            let g = self.grains[k];
            // What is on its way to the player finds them wherever it is.
            if g.mind == Mind::Reel || !takes(&g) { k += 1; continue; }
            let ground = self.floor.ground_at(g.x, g.y);
            let Some(to) = hole.leads(from, lie.world_of([g.x, g.y, ground + g.h]), g.vh) else { k += 1; continue };
            self.grain_out(k);
            let [x, y, z] = off(&lie, &links.lie(to));
            goes.push(Goes { from, to, what: Through::Grain(g.elsewhere([x, y, z + ground])) });
        }
    }
    /// A piece can meet a second opening before it comes to rest.
    fn pieces_through(&mut self, links: &Links, hole: &Hole, goes: &mut Vec<Goes>) {
        let from = self.floor.place;
        let lie = links.lie(from);
        let to = |x: f32, y: f32, z: f32, up: f32| hole.leads(from, lie.world_of([x, y, z]), up);
        let by = |to: PlaceId| off(&lie, &links.lie(to));
        let mut k = 0;
        while k < self.lost.len() {
            let l = &self.lost[k];
            // Its height counts from the ground it is over, and so does a grain's.
            let ground = self.floor.ground_at(l.at.0, l.at.1);
            let Some(to) = to(l.at.0, l.at.1, ground + l.at.2, l.v.2).filter(|_| l.goes_free() && hole.fits_piece(&lie, l)) else { k += 1; continue };
            let mut l = self.lost.remove(k);
            let by = by(to);
            l.goes_by(V(by[0], by[1], by[2] + ground));
            goes.push(Goes { from, to, what: Through::Piece(l.into()) });
        }
        // A thing on the move is a piece that says which.
        let mut k = 0;
        while k < self.lost.len() {
            let l = &self.lost[k];
            let ground = self.floor.ground_at(l.at.0, l.at.1);
            let Some((i, to)) = l.goods().zip(to(l.at.0, l.at.1, ground + l.at.2, l.v.2))
                .filter(|&(i, _)| self.floor.things.get(i).is_some_and(|t| !t.gone) && hole.fits_piece(&lie, l)) else { k += 1; continue };
            let mut l = self.lost.remove(k);
            let t = self.floor.things[i].clone();
            self.floor.things[i].gone = true;
            let [x, y, z] = by(to);
            l.goes_by(V(x, y, z + ground));
            goes.push(Goes { from, to, what: Through::Goods(Box::new((t, l))) });
        }
    }
    /// What runs has come over the brink: it falls as drops, and each is again what it was where it lands. A film stays on the stone.
    fn runs_over(&mut self, hole: &Hole, lie: &Lie) {
        if self.pools.cells.is_empty() && self.streams.reaches.is_empty() { return; }
        let lip = lie.local_of([0., 0., hole.high()])[2];
        for (x, y) in hole.tiles() {
            let (x, y) = lie.under(x, y);
            let partial = hole.partial();
            let bounds = if partial {
                let [a, b, u, v] = hole.bounds();
                let [a, b, _] = lie.local_of([a, b, 0.]);
                let [u, v, _] = lie.local_of([u, v, 0.]);
                [a, b, u, v]
            } else { [x as f32, y as f32, x as f32 + 1., y as f32 + 1.] };
            self.stream_over(x, y, lip, bounds);
            for at in self.pools.tile(x, y) {
                let Some(c) = self.pools.place(at).map(|i| self.pools.cells[i]).filter(|c| runs(c.stuff) > 0. && c.stuff.row().flow.is_some()) else { continue };
                let (mut sx, mut sy) = self.pools.spot(at);
                let mut share = 1.;
                if partial {
                    let [x, y, a, b] = bounds;
                    let grid = crate::tuning::wet::CELLS as f32;
                    let half = 0.5 / grid;
                    let (x, y) = (x.larger(sx - half), y.larger(sy - half));
                    let (a, b) = (a.smaller(sx + half), b.smaller(sy + half));
                    if a <= x || b <= y { continue; }
                    (sx, sy, share) = ((x + a) * 0.5, (y + b) * 0.5, (a - x) * (b - y) * grid * grid);
                }
                let from = lip - self.floor.ground_at(sx, sy) - 0.02;
                let available = (c.deep / DROP) as usize;
                let drops = if partial {
                    shaft_drops(c.deep * share / DROP, self.pools.run.beat.wrapping_add(at), 256).smaller(available)
                } else { available };
                for k in 0..drops {
                    if self.grains.len() >= GRAINS_MAX { return; }
                    self.pools.lift(at, DROP);
                    let (px, py) = self.pools.spot(at);
                    let (u, v) = (self.pools.whim(px + k as f32, py) - 0.5, self.pools.whim(px, py + k as f32) - 0.5);
                    let (x, y, u, v) = if partial { (sx, sy, 0., 0.) } else { (px + u * 0.2, py + v * 0.2, u, v) };
                    self.grains.push(Grain::dust(x, y, from, (u * 0.3, v * 0.3, 0.), c.stuff, c.stuff.row().flow.map_or([200; 3], |f| f.rgb)).shaft_drop());
                }
            }
        }
    }

    /// Heaps have no support where their cell lies in the shaft. Offer the exposed layer to the floor below.
    fn heaps_over(&self, hole: &Hole, lie: &Lie, goes: &mut Vec<Goes>) {
        if self.pools.runs == self.pools.cells.len() { return; }
        let lip = lie.local_of([0., 0., hole.high()])[2];
        let cells: Vec<_> = hole.tiles().flat_map(|(x, y)| {
            let (x, y) = lie.under(x, y);
            self.pools.tile(x, y)
        }).filter_map(|at| {
            let c = self.pools.cells[self.pools.place(at)?];
            if !matches!(c.stuff, Stuff::Sand | Stuff::Gravel | Stuff::Earth) || c.wet > 0. { return None; }
            let tile = self.pools.tile_of(at);
            let (x, y) = self.pools.spot(at);
            let [a, b, _] = lie.world_of([x, y, 0.]);
            (hole.has(a, b) && self.floor.tiles[tile] == Tile::Floor && self.floor.flags[tile] & SOLID == 0
                && self.floor.deck_over(tile).is_none() && self.floor.bare_at(x, y) < lip)
                .then_some((at, c.stuff))
        }).collect();
        if !cells.is_empty() {
            goes.push(Goes { from: hole.over, to: hole.under, what: Through::Heaps(cells) });
        }
    }

    /// The lower floor takes only what can actually land. Whatever it cannot take is still in the source cell.
    fn gives_heaps(&mut self, from: PlaceId, to: PlaceId, cells: Vec<(u32, Stuff)>) {
        let [dx, dy, _] = off(&self.links().lie(from), &self.links().lie(to));
        let Some(cells) = self.place_within(from, |w| cells.into_iter().filter_map(|(at, stuff)| {
            let c = w.pools.cells[w.pools.place(at)?];
            if c.stuff != stuff || c.wet > 0. { return None; }
            let (x, y) = w.pools.spot(at);
            Some((at, stuff, c.deep.smaller(1.), x + dx, y + dy))
        }).collect::<Vec<_>>()) else { return };
        if cells.is_empty() { return; }
        let Some(taken) = self.place_within(to, |w| {
            let mut taken = Vec::new();
            for (at, stuff, much, x, y) in cells {
                if !w.floor.inside(x.floor() as i32, y.floor() as i32) { continue; }
                let tile = w.floor.idx(x, y);
                if w.floor.tiles[tile] != Tile::Floor || w.floor.flags[tile] & SOLID != 0 { continue; }
                let cell = w.pools.cell(x, y);
                if w.pools.place(cell).is_some_and(|i| {
                    let c = w.pools.cells[i];
                    c.wet > 0. || c.under.is_some() || !matches!(c.stuff, Stuff::Sand | Stuff::Gravel | Stuff::Earth)
                }) { continue; }
                let got = w.flow_enter(cell, stuff, much);
                if got > 0. {
                    w.pools.run.came(stuff, got);
                    taken.push((at, got));
                }
            }
            taken
        }) else { return };
        if taken.is_empty() { return; }
        self.place_within(from, |w| for (at, got) in taken {
            w.pools.lift(at, got);
            for side in 0..4 {
                if let Some(n) = w.pools.beside(at, side) && w.pools.of_heap(n) { w.pools.wake(n); }
            }
        }).expect("the shaft source stays awake while the destination is filled");
    }

    fn stream_over(&mut self, x: i32, y: i32, lip: f32, [a, b, u, v]: [f32; 4]) {
        let Some(on) = self.streams.place(&self.floor, x as f32 + 0.5, y as f32 + 0.5) else { return };
        let r = self.streams.reaches[on as usize];
        if r.to.is_some() { return; }
        use crate::tuning::wet::CELLS;
        // The course stores flux in tiles cubed per second. A drop represents part of a wet cell.
        let (width, height) = (u - a, v - b);
        let flux = (r.z - r.bed) * r.speed * (CELLS * CELLS) as f32 * DT / DROP;
        let beat = self.streams.beat();
        let capacity = GRAINS_MAX.saturating_sub(self.grains.len());
        let water = stream_shaft_drops(flux, width * height, beat).smaller(capacity);
        let floor = &self.floor;
        let drop = |k: usize, stuff: Stuff, lit: bool| {
            let cell = beat.wrapping_mul(5).wrapping_add(k as u32) % (CELLS * CELLS) as u32;
            let (px, py) = (a + width * ((cell % CELLS as u32) as f32 + 0.5) / CELLS as f32,
                b + height * ((cell / CELLS as u32) as f32 + 0.5) / CELLS as f32);
            let h = lip - floor.ground_at(px, py) - 0.02;
            let mut drop = Grain::dust(px, py, h, (0., 0., -0.08), stuff, stuff.row().flow.map_or([200; 3], |f| f.rgb)).shaft_drop();
            if lit { drop.heat = 1.; }
            drop
        };
        for k in 0..water { self.grains.push(drop(k, Stuff::Water, false)); }

        // Floating matter crosses only as fast as the current can carry it. Debit each drop once.
        let limit = water.smaller(capacity - water);
        let mut sent = 0;
        for a in self.streams.adrift.iter_mut().filter(|a| a.on == on && a.floats()) {
            if sent == limit { break; }
            let count = (limit - sent).smaller((a.much / DROP) as usize);
            for k in sent..sent + count { self.grains.push(drop(water + k, a.stuff, a.lit)); }
            a.much -= count as f32 * DROP;
            sent += count;
        }
    }

    /// Step existing floor-owned shots with every destination's roof available to the trace.
    /// Later arrivals spend only the remainder sent with them.
    pub(crate) fn follow_flying_shafts(&mut self, goes: &mut Vec<Goes>) {
        self.flying_shafts_step();
        let active: Vec<_> = self.sim.links.awake.iter().filter(|l| !l.sim.flying_shafts.is_empty()).map(|l| l.floor.place).collect();
        for id in active { self.edits_linked_floor(id, World::flying_shafts_step); }
        goes.append(&mut self.sim.shaft_exits);
        self.send_surface_cuts();
    }

    pub(crate) fn sends_shaft(&mut self, to: PlaceId, shaft: crate::arsenal::FlyingShaft, left: f32) {
        self.sim.shaft_exits.push(Goes { from: self.floor.place, to, what: Through::Shaft(shaft, left) });
    }

    fn gives_shaft(&mut self, mut from: PlaceId, mut to: PlaceId, mut shaft: crate::arsenal::FlyingShaft, mut left: f32) {
        // A fast shaft can cross several mouths in the same step. Bound the work even at a coincident boundary.
        for _ in 0..self.links().holes.len() {
            if to != self.floor.place && !self.links().awake().any(|id| id == to) {
                let Some(l) = self.asleep.wakes(to) else { break };
                self.sim.links.awakens(l);
            }
            let by = off(&self.links().lie(from), &self.links().lie(to));
            let delta = V(by[0], by[1], by[2]);
            let mut there = shaft;
            there.shot.at = there.shot.at + delta;
            there.before = there.before + delta;
            let mut result = None;
            self.edits_linked_floor(to, |w| result = w.continue_shaft(there, left));
            self.send_surface_cuts();
            let Some((next, again, rest)) = result else { return };
            (from, to, shaft, left) = (to, next, again, rest);
        }
        self.place_within(from, |w| w.settle_shaft(shaft));
    }

    /// And puts it where it comes out.
    pub(crate) fn gives_over(&mut self, g: Goes) {
        let Goes { from, to, what } = g;
        let what = match what {
            Through::Heaps(cells) => return self.gives_heaps(from, to, cells),
            Through::Shaft(shaft, left) => return self.gives_shaft(from, to, shaft, left),
            other => other,
        };
        // In that very step the player may have gone away, and the place with them.
        let mut there = to == self.floor.place || self.links().awake().any(|p| p == to);
        if !there && (matches!(&what, Through::Goods(_)) || matches!(&what, Through::Grain(g) if g.is_shaft_drop()))
            && let Some(l) = self.asleep.wakes(to) {
            self.sim.links.awakens(l);
            there = true;
        }
        let back = if there { self.place_within(to, |w| w.comes_through(what)).flatten() } else { Some(what) };
        if let Some(what) = back {
            let by = off(&self.links().lie(to), &self.links().lie(from));
            self.place_within(from, |w| w.comes_through(what.goes_by(by)));
        }
    }
    /// What there is no room for is given back.
    pub(crate) fn comes_through(&mut self, what: Through) -> Option<Through> {
        match what {
            Through::Body(mut m) => {
                m.id = self.id_new();
                m.room = self.floor.room_of(m.x, m.y);
                self.mobs.push(*m);
            }
            Through::Piece(mut l) => {
                // Whose it was is not here.
                (l.id, l.owner) = (self.id_new(), if l.owner == u32::MAX { u32::MAX } else { 0 });
                l.goes_by(V(0., 0., -self.floor.ground_at(l.at.0, l.at.1)));
                self.lost.push(*l);
            }
            Through::Goods(g) => {
                let (t, mut l) = *g;
                let (x, y) = (l.at.0, l.at.1);
                let room = self.floor.room_of(x, y).max(0) as usize;
                // What is written on a slip is about the floor it was on.
                let n = if t.kind == ThingKind::Slip { crate::secrets::FROM_ABOVE } else { t.n };
                let to = self.floor.add_thing(t.kind, x, y, room);
                *to = Thing { id: to.id, room, x, y, solid: to.solid, n, ..t };
                l.shard.as_mut().expect("a loose thing has a shard").goods = Some(to.id);
                l.id = self.id_new();
                l.goes_by(V(0., 0., -self.floor.ground_at(x, y)));
                self.lost.push(l);
            }
            Through::Heaps(_) | Through::Shaft(..) => return Some(what),
            Through::Grain(_) if self.grains.len() >= GRAINS_MAX => return Some(what),
            Through::Grain(mut g) => { g.h -= self.floor.ground_at(g.x, g.y); self.grains.push(g); }
        }
        None
    }
    /// Somebody who is after the player where the player is not any more: if they see where that one went, they go there and jump. Whether they do.
    /// Both Wardens keep their floors.
    pub(crate) fn goes_after(&self, m: &mut Mob) -> bool {
        if m.mode != Mode::Chase || matches!(m.kind, MobKind::Warden | MobKind::Crown) { return false; }
        let Some(&(_, x, y)) = self.links().went.iter().find(|w| w.0 == self.floor.place) else { return false };
        let (dx, dy, eye) = (x - m.x, y - m.y, m.z + 1.2);
        let d = dx.hypotenuse(dy);
        if d > AFTER || !crate::nav::sees(&self.floor, (m.x, m.y, eye), (x, y, eye), false) { return false; }
        m.timer -= DT;
        if m.timer < 0. { m.set(Mode::Idle); return true; }
        let speed = crate::tuning::BONE_SPEED * m.legs();
        if d > JUMPS { self.go(m, (x, y), speed, 0.3); return true; }
        // Over an edge nobody goes who minds it.
        let step = (speed * m.pace() * DT).smaller(d) / d.larger(1e-3);
        self.mob_slides(m, dx * step, dy * step, 0.3, false);
        true
    }
    /// Whoever's eyes have gone through a hole is in the other place from now on, and this one goes on without them. It is seen from there
    /// as it was from here, so nobody notices but by looking up.
    pub(crate) fn player_goes_through(&mut self) {
        let (p, from) = (&self.player, self.floor.place);
        let (here, up) = (self.links().lie(from), p.vz);
        let eyes = here.world_of([p.x, p.y, p.z + EYE_H]);
        let Some((hole, to)) = self.links().holes.iter().filter(|h| h.fits_body(eyes[0], eyes[1], crate::tuning::PLAYER_R))
            .find_map(|h| h.leads(from, eyes, up).map(|to| (*h, to))) else { return };
        let [x, y, _] = here.world_of([self.floor.exit.0, self.floor.exit.1, 0.]);
        let paid = self.depth > 0 && to == PlaceId::of(self.depth + 1, self.cycle) && hole.has(x, y)
            && self.floor.things.iter().any(|t| t.kind == ThingKind::Stairs && t.n < crate::ways::UP && t.on);
        let first = take(&mut self.sim.links.first).filter(|_| self.links().awake().any(|p| p == to));
        if let Some(odds) = first.clone() { self.begins_below(*odds); }
        let (toll, (x, y)) = (self.toll, (self.player.x, self.player.y));
        let new = self.sim.links.firsts.iter().any(|f| f.0 == to);
        self.sim.links.went.retain(|w| w.0 != from && w.0 != to);
        self.sim.links.went.push((from, x.floor() + 0.5, y.floor() + 0.5));
        let Some(by) = (if self.party.alone() { self.changes_place(to) } else { self.party_moves(to) }) else { return };
        let p = &mut self.player;
        for (x, y) in [(&mut p.x, &mut p.y), (&mut p.px, &mut p.py), (&mut p.stood.0, &mut p.stood.1)] { *x += by[0]; *y += by[1]; }
        (p.z, p.pz) = (p.z + by[2], p.pz + by[2]);
        self.player.room = self.floor.room_of(self.player.x, self.player.y);
        let arrived = self.first_here();
        let room = self.player.room as usize;
        if self.up(self.seated()) && self.floor.rooms.get(room).is_some_and(|r| r.kind == RoomKind::Secret && !r.visited) {
            self.enter_room(room);
        }
        if arrived {
            if paid {
                (self.player.keys, self.player.kits) = (0, crate::tuning::KITS);
                self.player.arms.new_floor();
            } else { self.owes_below(toll); }
            self.emit(Ev::FloorStart, self.player.x, self.player.y, self.depth as f32);
            self.write_checkpoint();
        }
        if first.is_some() { self.emit(Ev::FloorStart, self.player.x, self.player.y, self.depth as f32); self.write_checkpoint(); }
        // The lamp came along: this picture is lit by it already.
        self.party_lights();
        self.party_fell(from, new);
    }
    /// Whether this is the first time anybody is on a floor that was awake before that, for the ground over it had given way: said once, whichever way
    /// they came. What is odd on it came with the floor.
    pub(crate) fn first_here(&mut self) -> bool {
        let Some(k) = self.sim.links.firsts.iter().position(|f| f.0 == self.floor.place) else { return false };
        let here = self.odds.here.take();
        // It was drawn when the floor woke. What has been given since is given.
        let (gift, bare) = (self.odds.gift, self.odds.known.as_ref().map(|k| k.bare));
        self.odds = self.sim.links.firsts.remove(k).1;
        (self.odds.here, self.odds.gift) = (here, gift);
        if let (Some(k), Some(bare)) = (&mut self.odds.known, bare) { k.bare = bare; }
        (self.player.ill, self.player.mends) = (0., 0.);
        true
    }
    /// The first time, in mid air: what `go_under` does for whoever takes the stair.
    fn begins_below(&mut self, odds: crate::odd::Odds) {
        self.leave_shafts();
        self.note_open();
        let (new, p) = (self.carried(), take(&mut self.player));
        self.player = Player { x: p.x, y: p.y, px: p.px, py: p.py, z: p.z, pz: p.pz, vx: p.vx, vy: p.vy, vz: p.vz, stood: p.stood, face: p.face, room: p.room, raise: p.raise, lamp_up: p.lamp_up, sees: p.sees,
            weapon: if new.weapons.contains(&p.weapon) { p.weapon } else { new.weapon }, ..new };
        self.home_left();
        (self.ways.by, self.ways.dives) = (0, self.ways.dives + 1);
        self.odds = odds;
        self.odds.here = None;
    }
    /// The tiles here whose roof has a hole through it to another place.
    pub fn roof_holes(&self) -> Vec<usize> { self.floor.roof_holes.clone() }
    /// What is to be seen through the holes of the place that is here: each place once, through all the holes that lead there.
    pub fn sights(&self) -> Vec<Sight> {
        let (from, links) = (self.floor.place, self.links());
        let mut all: Vec<Sight> = vec![];
        if !links.on() { return all; }
        let lie = links.lie(from);
        for h in links.holes.iter().filter(|h| h.over == from || h.under == from) {
            let [x, y, a, b] = h.bounds();
            let (down, c) = (h.over == from, lie.local_of([x, y, h.high()]));
            let (to, open) = (if down { h.under } else { h.over }, ([c[0], c[1], a - x, b - y], c[2]));
            match all.iter_mut().find(|s| s.to == to) { Some(s) => s.open.push(open), None => all.push(Sight { to, by: off(&lie, &links.lie(to)), open: vec![open], down }) }
        }
        all
    }
    fn id_new(&mut self) -> u32 { self.sim.next_id += 1; self.sim.next_id - 1 }
}

/// The lab's room over another that is like it, with a hole in its floor.
impl World {
    pub fn lab_two(seed: u32) -> World {
        let (hx, hy, hw, hh) = HOLE;
        let room = |depth: u32| {
            let mut f = Floor::lab(seed);
            // Off the way of the hole.
            f.things.retain(|t| (t.x - 10.).hypotenuse(t.y - 7.) > 2.);
            for (i, t) in f.things.iter_mut().enumerate() { t.id = i; }
            (f.depth, f.tall) = (depth, true);
            f
        };
        let (mut over, mut under) = (room(1), room(2));
        let high = over.ceil[(hy * over.w + hx) as usize];
        // The lower one's ceiling is the stone's underside.
        let nought = -((high + SLAB) * CELLS as f32) as i32;
        for (x, y) in (hy..hy + hh).flat_map(|y| (hx..hx + hw).map(move |x| (x, y))) {
            let i = (y * over.w + x) as usize;
            over.ground[i] = -SLAB - WELL;
            under.ceil[i] = high + SLAB + OPEN;
        }
        let (mut w, below) = (World::lab_on(over), World::lab_on(under).place_lifts());
        w.player.lives = 9;
        w.player.max_lives = 9;
        w.sim.checkpoint.clear();
        let (a, b) = (w.floor.place, below.floor.place);
        let mut lie = Lie::LAND;
        lie.nought = nought;
        w.sim.links = Links {
            lies: vec![(a, Lie::LAND), (b, lie)],
            holes: vec![Hole { over: a, under: b, x: hx, y: hy, w: hw, h: hh, at: -(SLAB * CELLS as f32) as i32 }],
            ..Default::default()
        };
        w.sim.links.bind_floor(&mut w.floor);
        w.sim.links.awakens(below);
        // Something to go through it from the first step on.
        w.lab_beast(MobKind::Bonehand, hx as f32 + 1., hy as f32 + 1.);
        if let Some(m) = w.mobs.last_mut() { (m.z, m.pz) = (0., 0.); }
        for k in 0..240 { w.lab_spilt(Stuff::Bone, hx as f32 + (k % 15) as f32 / 15. * hw as f32, hy as f32 + (k % 16) as f32 / 16. * hh as f32, 0.); }
        w
    }
}

/// The yard over the first floor, as the country lies (`lie::Whole`), and a hole in it.
impl World {
    /// For the lab: the first floor is there already, as the stair would find it, and the ground over a room of it has fallen in. The next yard's
    /// where there is no such room under this one.
    pub fn lab_shaft(seed: u32) -> World {
        let mut w = (seed..seed + 64).find_map(World::with_shaft).expect("one yard in so many has a room under it");
        let h = w.links().holes[0];
        w.sets_down(h.x as f32 - 0.6, h.y as f32 + 0.5);
        w.player.face = 0.;
        w
    }
    pub fn with_shaft(seed: u32) -> Option<World> {
        let mut w = World::above(seed, crate::data::Delver::ALL[0]);
        (w.links().on() || w.shaft(false)).then_some(w)
    }
    /// Cut both ends of a gate shaft together, after checking the starting chamber's landing.
    fn gate_shaft(&mut self, below: &mut Lifted, lie: Lie) -> Option<Hole> {
        let (x, y) = self.floor.gate_mouth()?;
        let (a, b) = lie.under(x, y);
        if !crate::lie::gate_landing(&below.floor, a, b, None) { return None; }
        let ledges = [(1, 1, 0), (1, 0, 0), (0, 0, 1), (0, 1, 2)];
        let sill = self.floor.bare_at(x as f32 + 0.5, y as f32 + 2.5);
        let at = ((sill - SLAB) * CELLS as f32).floor() as i32;
        let high = (at - lie.nought) as f32 / CELLS as f32;
        let bed = below.floor.ground[(b * below.floor.w + a) as usize];
        if high - bed > LEDGES.0 + 3. * LEDGES.1 || high + OPEN - bed < crate::heights::HEAD { return None; }
        for (dx, dy, n) in ledges {
            let up = ((y + dy) * self.floor.w + x + dx) as usize;
            self.floor.ground[up] = at as f32 / CELLS as f32 - WELL;
            self.floor.treads[up] = 0;
            self.floor.opened.push(up);
            let down = ((b + dy) * below.floor.w + a + dx) as usize;
            below.floor.ceil[down] = high + OPEN;
            below.floor.ground[down] = bed.larger(high - LEDGES.0 - n as f32 * LEDGES.1);
            below.floor.opened.push(down);
        }
        // The last ledge can be higher than the chamber's original headroom.
        let exit = ((b + GATE_EGRESS.1) * below.floor.w + a + GATE_EGRESS.0) as usize;
        let last = below.floor.ground[((b + 1) * below.floor.w + a) as usize];
        below.floor.ceil[exit] = below.floor.ceil[exit].larger(last + crate::heights::HEAD + gem_matter::GRAIN);
        below.floor.opened.push(exit);
        Some(Hole { over: self.floor.place, under: below.floor.place, x, y, w: 2, h: 2, at })
    }

    pub(crate) fn shaft(&mut self, gate: bool) -> bool {
        let mut b = self.clone();
        b.go_under(0);
        let first = b.odds.clone();
        let known = b.lie_here();
        let mut below = b.place_lifts();
        let lie = known.unwrap_or_else(|| crate::lie::Whole::new(self.seed, &self.floor).hang(&below.floor));
        let hole = if gate { self.gate_shaft(&mut below, lie) } else { None };
        let Some(hole) = hole.or_else(|| self.yard_shaft(&mut below, lie)) else { return false };
        (self.floor.tall, below.floor.tall) = (true, true);
        (self.sim.dirty, below.sim.dirty) = (true, true);
        below.sky.follows(&self.sky);
        let links = &mut self.sim.links;
        links.lies = vec![(hole.over, Lie::LAND), (hole.under, lie)];
        links.holes.push(hole);
        links.bind_floor(&mut self.floor);
        links.awakens(below);
        links.first = Some(first.into());
        true
    }

    fn yard_shaft(&mut self, below: &mut Lifted, lie: Lie) -> Option<Hole> {
        let (wide, long) = SHAFT;
        let (yx, yy, yw, yh) = crate::land::YARD;
        // Dry and level ground up there with nothing on it nor beside it, and the same in a room under it that one gets out of.
        let ways = below.floor.reachable(false);
        let bare = |f: &Floor, x: i32, y: i32| (y - 1..y + long + 1).all(|b| (x - 1..x + wide + 1).all(|a| {
            f.inside(a, b) && { let i = (b * f.w + a) as usize; f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.door_at[i] < 0 && f.ground[i] == f.ground[(y * f.w + x) as usize] } }))
            && !f.things.iter().any(|t| !t.gone && (x as f32 - 0.6..(x + wide) as f32 + 0.6).contains(&t.x) && (y as f32 - 0.6..(y + long) as f32 + 0.6).contains(&t.y));
        let room = |x: i32, y: i32| { let f = &below.floor; bare(f, x, y) && { let i = (y * f.w + x) as usize; ways[i] && f.room_at[i] >= 0 && matches!(f.rooms[f.room_at[i] as usize].kind, RoomKind::Start | RoomKind::Normal) }
            && !below.mobs.iter().any(|m| (m.x - x as f32 - 1.).hypotenuse(m.y - y as f32 - 1.) < 2.) && !below.pools.cells.iter().any(|c| { let p = below.pools.spot(c.at); (p.0 - x as f32 - 1.).abs() < 1. && (p.1 - y as f32 - 1.).abs() < 1. }) };
        let far = |x: i32, y: i32| (2 * x + wide - 2 * yx - yw).pow(2) + (2 * y + long - 2 * yy - yh).pow(2);
        let mut all: Vec<(i32, i32)> = (yy + 1..yy + yh - long).flat_map(|y| (yx + 1..yx + yw - wide).map(move |x| (x, y))).collect();
        all.sort_by_key(|&(x, y)| (far(x, y), y, x));
        let start = self.floor.start;
        let (x, y) = all.into_iter().find(|&(x, y)| { let q = lie.under(x, y); (x as f32 + 1. - start.0).hypotenuse(y as f32 + 1. - start.1) > 3. && bare(&self.floor, x, y) && !(0..long).any(|b| (0..wide).any(|a| self.floor.courtyard_ward((x + a) as f32, (y + b) as f32))) && room(q.0, q.1) })?;
        let i = |f: &Floor, x: i32, y: i32| (y * f.w + x) as usize;
        let at = ((self.floor.ground[i(&self.floor, x, y)] - SLAB) * CELLS as f32).floor() as i32;
        // From one ledge down to the next, and round: a fall that costs nothing each time.
        let q = lie.under(x, y);
        let round = [(0, 0), (1, 0), (1, 1), (0, 1)];
        let high = (at - lie.nought) as f32 / CELLS as f32;
        for (k, (a, b)) in round.into_iter().enumerate() {
            let (up, down) = (i(&self.floor, x + a, y + b), i(&below.floor, q.0 + a, q.1 + b));
            self.floor.ground[up] = at as f32 / CELLS as f32 - WELL;
            self.floor.soil[up] = Soil::Built;
            below.floor.ceil[down] = high + OPEN;
            below.floor.ground[down] = below.floor.ground[down].larger(high - LEDGES.0 - k as f32 * LEDGES.1);
        }
        Some(Hole { over: self.floor.place, under: below.floor.place, x, y, w: wide, h: long, at })
    }
}

impl World {
    /// Uncover the shaft opposite the stair and fit its stone ledges into the chamber below.
    pub(crate) fn stair_shaft(&mut self, stair: usize) -> bool {
        let from = self.floor.place;
        let to = PlaceId::of(self.depth + 1, self.cycle);
        let (x, y) = (self.floor.exit.0.floor() as i32, self.floor.exit.1.floor() as i32);
        let i = self.floor.idx(self.floor.exit.0, self.floor.exit.1);
        if self.depth == crate::tuning::FLOORS && !self.links().lies.iter().any(|l| l.0 == to) {
            self.lie_found(&Floor::crown_chamber(self.seed));
        }
        let (a, b) = (self.links().lie(from), self.links().lie(to));
        if self.lie_here().is_none() || !self.links().lies.iter().any(|l| l.0 == to)
            || self.floor.tiles[i] != Tile::Floor || self.floor.flags[i] & SOLID != 0 || self.floor.door_at[i] >= 0
            || self.floor.steps_in(i).is_some() || self.floor.deck_over(i).is_some()
        { return false; }
        let [wx, wy, _] = a.world_of([self.floor.exit.0, self.floor.exit.1, 0.]);
        if let Some(h) = self.links().holes.iter().find(|h| h.over == from && h.has(wx, wy)) {
            let clear = h.under == to && h.fits_body(wx, wy, crate::tuning::PLAYER_R);
            if clear { self.floor.things[stair].on = true; }
            return clear;
        }
        let o = a.over(x, y);
        if self.links().holes.iter().any(|h| h.over == from && h.tiles().any(|p| p == o)) { return false; }
        let q = b.under(o.0, o.1);
        let at = a.nought + ((self.floor.bed(i) - SLAB) * CELLS as f32).floor() as i32;
        let high = (at - b.nought) as f32 / CELLS as f32;
        let Some(ledge) = self.below_fits(|w, f| w.stair_ledges(f, (a, b), q, high)) else { return false; };
        self.sim.links.holes.push(Hole { over: from, under: to, x: o.0, y: o.1, w: 1, h: 1, at });
        self.place_within(to, |w| {
            for (j, z, ceil) in ledge {
                w.floor.ground[j] = z;
                w.floor.ceil[j] = ceil;
                w.floor.opened.push(j);
            }
            w.floor.tall = true;
            w.sim.links.bind_floor(&mut w.floor);
            w.rebuild();
        });
        self.floor.ground[i] = (at - a.nought) as f32 / CELLS as f32 - WELL;
        self.floor.opened.push(i);
        self.floor.things[stair].on = true;
        self.floor.tall = true;
        self.sim.links.bind_floor(&mut self.floor);
        self.sim.dirty = true;
        true
    }

    fn stair_ledges(&self, f: &Floor, (a, b): (Lie, Lie), (x, y): (i32, i32), high: f32) -> Option<[(usize, f32, f32); 3]> {
        let room = f.room_of(f.start.0, f.start.1);
        let clear = |x, y| {
            if !f.inside(x, y) { return None; }
            let j = (y * f.w + x) as usize;
            (room >= 0 && f.room_at[j] == room as i16 && f.tiles[j] == Tile::Floor && f.flags[j] & SOLID == 0
                && f.door_at[j] < 0 && f.steps_in(j).is_none() && f.deck_over(j).is_none()
                && !f.opened.contains(&j) && !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == j)).then_some(j)
        };
        let first = clear(x, y)?;
        let dz = (a.nought - b.nought) as f32 / CELLS as f32;
        let ceiling = |x, y| {
            let o = b.over(x, y);
            let (x, y) = a.under(o.0, o.1);
            self.floor.inside(x, y).then(|| self.floor.bed((y * self.floor.w + x) as usize) + dz - SLAB)
        };
        let head = crate::heights::HEAD + gem_matter::GRAIN;
        let top = high - LEDGES.0;
        if f.bed(first) > top || top + head > high + OPEN { return None; }
        const SIDES: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];
        SIDES.into_iter().find_map(|(dx, dy)| {
            let (u, v) = (x + dx, y + dy);
            let second = clear(u, v)?;
            let middle = f.bed(second).larger(top - LEDGES.1);
            let cap = f.ceil[second].larger(top + head);
            if cap > ceiling(u, v)?.larger(f.ceil[second]) || middle > top { return None; }
            SIDES.into_iter().find_map(|(dx, dy)| {
                let (u, v) = (u + dx, v + dy);
                let last = clear(u, v)?;
                let end = f.ceil[last].larger(middle + head);
                if last == first || f.bed(last) > middle || middle - f.bed(last) > LEDGES.1
                    || end > ceiling(u, v)?.larger(f.ceil[last]) { return None; }
                Some([(first, top, high + OPEN), (second, middle, cap), (last, f.ground[last], end)])
            })
        })
    }

    /// For measuring: whatever sleeps is awake from now on, with no hole anywhere.
    pub fn lab_wakes(&mut self) {
        let mut all: Vec<Lifted> = take(&mut self.asleep.0).into_iter().map(std::sync::Arc::unwrap_or_clone).collect();
        all.sort_by_key(|l| l.floor.place);
        for l in &mut all { l.grains.reserve(GRAINS_MAX.saturating_sub(l.grains.len())); }
        self.sim.links.awake = all;
    }
    /// And only the one the player is in, as if there were no other.
    pub fn lab_alone(&mut self) {
        self.sim.links = Links::default();
        self.sim.links.bind_floor(&mut self.floor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Delver;
    use crate::ether::Body;
    use crate::pack::Pack;
    use gem_matter::{Figure, Part, R, plan};

    #[test]
    fn a_brook_trickles_through_one_excavation_column() {
        let wet = crate::tuning::wet::CELLS as f32;
        let grid = crate::land::BORE_GRID as f32;
        let flux = crate::tuning::stream::STANDS * crate::tuning::stream::RUNS * wet * wet * DT / DROP;
        let actual: usize = (1..=1300).map(|beat| stream_shaft_drops(flux, 1. / (grid * grid), beat)).sum();
        assert_eq!(actual, 2);
    }

    #[test]
    fn water_and_oil_land_below_a_shaft_out_of_sight() {
        let mut w = World::lab_shaft(3);
        let hole = w.links().holes[0];
        let (x, y) = hole.middle();
        let lower = |w: &World| w.links().awake.iter().position(|l| l.floor.place == hole.under).unwrap();
        let stock = |w: &World| {
            let l = &w.links().awake[lower(w)];
            [Stuff::Water, Stuff::Oil].map(|s| (l.pools.all_of(s), l.pools.gone(s, crate::flow::Why::Lost)))
        };
        let [u, v, _] = w.links().lie(hole.under).local_of([x - 0.4, y - 0.3, 0.]);
        w.place_within(hole.under, |w| {
            assert_eq!(w.floor.tile(u, v), Tile::Floor);
            for at in w.pools.tile(u.floor() as i32, v.floor() as i32) {
                w.pools.lay(at, Stuff::Water, crate::tuning::drips::PUDDLE + DROP, 0.);
            }
        }).unwrap();
        let (before, beat) = (stock(&w), w.links().awake[lower(&w)].sim.beat);
        let (a, b) = (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0)
            .map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5))
            .find(|&(a, b)| (NEAR + 3. ..NEAR + 7.).contains(&(a - x).hypotenuse(b - y)) && !w.watery(a, b)
                && !w.links().near(hole.over, a, b)).expect("an open place beyond the shaft");
        w.sets_down(a, b);
        for (i, stuff) in [Stuff::Water, Stuff::Oil].into_iter().enumerate() {
            let at = w.pools.cell(x - 0.4 + i as f32 * 0.8, y - 0.3);
            w.pools.lay(at, stuff, DROP * 3.25, 0.);
        }
        let mut falls = vec![];
        w.lets_through(&mut falls);
        for g in falls { w.gives_over(g); }
        let drops = [Stuff::Water, Stuff::Oil].map(|s| w.links().awake[lower(&w)].grains.iter().filter(|g| g.stuff == s).count());
        assert_eq!(drops, [3, 3], "both liquids have already entered the lower room");
        let mut w = World::resume(&w.save_exact()).expect("the droplets are saved in flight");
        for _ in 0..180 {
            w.step(&Input::default());
            assert_eq!(w.floor.place, hole.over);
            assert!(!w.links().near(hole.over, w.player.x, w.player.y));
            assert_eq!(w.links().awake[lower(&w)].sim.beat, beat, "the empty room must not run a full tick");
        }
        for ((landed, lost), (was, was_lost)) in stock(&w).into_iter().zip(before) {
            assert!((landed - was - 3. * DROP).abs() < 1e-4, "{landed} lies below, with {was} there before");
            assert_eq!(lost, was_lost);
        }
        assert!(w.links().awake[lower(&w)].grains.iter().all(|g| !matches!(g.stuff, Stuff::Water | Stuff::Oil)));
    }

    #[test]
    fn one_shaft_crosses_the_courtyard_roof_and_lands_below_after_reload() {
        let (mut w, tile, (x, y)) = World::lab_yard_bore().expect("a courtyard pit above a laid roof");
        for _ in 0..24 {
            if w.floor.shaft_port(tile, false).is_some() { break; }
            w.lab_laid_bore_strike(x, y);
        }
        let source = w.floor.place;
        let hole = *w.links().holes.iter().find(|h| h.over == source && h.partial()).expect("the pick opened a fine shaft");
        let (x, y) = hole.middle();
        let [x, y, z] = w.links().lie(source).local_of([x, y, hole.high()]);
        let shaft = crate::arsenal::Shaft { at: V(x, y, z + 0.02), v: V(0., 0., -3.), head: 0, left: 8., damage: 2, rune: None };
        w.player.arms.shot.push(shaft);
        w.step(&Input::default());
        assert_eq!(w.floor.place, source);
        assert!(w.shafts().is_empty());

        let flying = |w: &mut World| w.place_within(hole.under, |lower| lower.flying_shafts().to_vec()).unwrap();
        let just_crossed = flying(&mut w);
        assert_eq!(just_crossed.len(), 1);
        let s = just_crossed[0];
        let mid = hole.middle();
        let [u, v, plane] = w.links().lie(hole.under).local_of([mid.0, mid.1, hole.high()]);
        assert!((s.before - V(u, v, plane)).len() < 1e-4);
        assert!(s.shot.at.2 < plane - 0.02, "unspent tick time advances the arrow below the plane: {s:?}");
        assert!(s.shot.left < shaft.left && s.shot.v.2 < shaft.v.2);

        let mut back = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{}", w.save_why_not()));
        assert_eq!(flying(&mut back), just_crossed);
        for world in [&mut w, &mut back] {
            for _ in 0..120 { world.step(&Input::default()); }
            assert_eq!(world.floor.place, source);
            assert!(flying(world).is_empty());
            assert!(world.lost.iter().all(|l| l.figure != Figure::Arrow));
            assert_eq!(world.place_within(hole.under, |lower| lower.lost.iter().filter(|l| l.figure == Figure::Arrow).count()), Some(1));
        }
    }

    #[test]
    fn a_shaft_checks_its_width_at_the_crossed_plane_in_either_direction() {
        let over = PlaceId(1);
        let under = PlaceId(2);
        let hole = Hole::fine(over, under, (2, 2), 0, [0, 0, 1, 1]);
        let links = Links { holes: vec![hole], ..Default::default() };
        let [left, near, right, far] = hole.bounds();
        let (x, y) = hole.middle();
        let (start, end) = (V(x - 0.2, y + 0.1, 1.), V(x + 0.2, y - 0.1, -1.));
        assert!(start.0 < left && end.0 > right && start.1 > far && end.1 < near);
        assert_eq!(links.shaft_pass(over, start, end, 0.01), Some((Some(under), 0.5)));
        assert_eq!(links.shaft_pass(under, end, start, 0.01), Some((Some(over), 0.5)));
        assert_eq!(links.shaft_pass(under, start, end, 0.01), None);
        let (start, end) = (V(left + 0.005, y, 1.), V(left + 0.005, y, -1.));
        assert_eq!(links.shaft_pass(over, start, end, 0.01), Some((None, 0.5)));
    }

    #[test]
    fn shallow_water_drips_through_the_wet_part_of_a_courtyard_shaft() {
        let (mut w, tile, (x, y)) = World::lab_yard_bore().expect("a courtyard pit above a laid roof");
        for _ in 0..24 {
            if w.floor.shaft_port(tile, false).is_some() { break; }
            w.lab_laid_bore_strike(x, y);
        }
        let port = w.floor.shaft_port(tile, false).expect("a narrow opening");
        let lie = w.links().lie(w.floor.place);
        let hole = *w.links().holes.iter().find(|h| h.over == w.floor.place && h.partial()).unwrap();
        let (a, b) = (x.floor() as i32, y.floor() as i32);
        let [left, near, right, far] = port.bounds;
        let grid = crate::tuning::wet::CELLS as f32;
        let half = 0.5 / grid;
        let overlap = |x: f32, y: f32| (right.smaller(x + half) - left.larger(x - half)).larger(0.)
            * (far.smaller(y + half) - near.larger(y - half)).larger(0.) * grid * grid;
        let (wet, rim) = (
            w.pools.tile(a, b).find(|&at| { let (x, y) = w.pools.spot(at); (0.01..=0.25).contains(&overlap(x, y)) }).unwrap(),
            w.pools.tile(a, b).find(|&at| { let (x, y) = w.pools.spot(at); overlap(x, y) == 0. }).unwrap(),
        );
        let depth = 2.4 * DROP;
        w.pools.lay(wet, Stuff::Water, depth, 0.);
        w.pools.lay(rim, Stuff::Water, depth, 0.);
        let mut w = World::resume(&w.save_exact()).expect("the shallow water and aperture survive a save");
        let depth_at = |w: &World, at| w.pools.cells[w.pools.place(at).unwrap()].deep;
        let before = w.grains.len();
        for _ in 0..256 {
            w.pools.run.beat = w.pools.run.beat.wrapping_add(1);
            w.runs_over(&hole, &lie);
        }
        let drops = &w.grains[before..];
        assert_eq!(drops.len(), 2);
        assert!(drops.iter().all(|g| g.stuff == Stuff::Water && port.contains(g.x, g.y)));
        assert!((depth_at(&w, wet) + drops.len() as f32 * DROP - depth).abs() < 1e-5);
        assert_eq!(depth_at(&w, rim), depth);
    }

    #[test]
    fn a_paid_stair_opens_a_continuous_way_down() {
        let mut w = World::new(0, Delver::ALL[0]).with_breaks();
        let stair = w.floor.things.iter().position(|t| t.kind == ThingKind::Stairs).unwrap();
        let t = &w.floor.things[stair];
        let out = t.out();
        let (x, y, face) = (t.x + out.0 * 0.7, t.y + out.1 * 0.7, (-out.1).arctangent2(-out.0));
        w.sets_down(x, y);
        w.mobs.clear();
        for t in &mut w.floor.things {
            if matches!(t.kind, ThingKind::Gem | ThingKind::Vein | ThingKind::Nest | ThingKind::Plinth | ThingKind::Lectern) { t.gone = true; }
        }
        w.player.gems = w.toll - 1;
        w.player.keys = 2;
        let (from, lives, height) = (w.floor.place, w.player.lives, w.player.z);
        let opens = Input { aim: Some(face), use_: true, ..Default::default() };
        w.step(&opens);
        assert_eq!(w.floor.place, from, "paying should open the stair while leaving the player in place");
        assert_eq!((w.player.x, w.player.y, w.player.z), (x, y, height));
        assert_eq!((w.player.gems, w.player.owed), (0, 1));
        let h = w.links().holes.iter().find(|h| h.over == from).copied().unwrap();
        w.step(&opens);
        assert_eq!(w.player.owed, 1);
        let [hx, hy, lip] = w.links().lie(from).local_of([h.x as f32 + 0.5, h.y as f32 + 0.5, h.high()]);
        let stone = gem_matter::Figure::Roundstone;
        w.lab_piece(stone, hx, hy, lip - w.floor.ground_at(hx, hy) + 0.4);
        let water = |w: &mut World| w.pools.all_of(Stuff::Water);
        let wet = w.place_within(h.under, water).unwrap();
        w.lab_pour(Stuff::Water, hx, hy);
        let mut w = World::resume(&w.save_exact()).unwrap();
        let mut bot = crate::bot::Bot::new(true);
        let mut last = w.links().lie(from).world_of([x, y, height]);
        let mut crossed = false;
        for _ in 0..150 {
            let input = if w.floor.place == from { bot.play(&w) } else { Input::default() };
            w.step(&input);
            let at = w.links().lie(w.floor.place).world_of([w.player.x, w.player.y, w.player.z]);
            assert!((0..3).all(|k| (at[k] - last[k]).abs() < 0.4), "{last:?} to {at:?}");
            if !crossed && w.floor.place == h.under {
                assert!(h.has(at[0], at[1]) && at[2] + EYE_H < h.high(), "crossed outside the aperture at {at:?}");
                assert!(w.player.vz < 0., "the fall is still in progress at the boundary");
                crossed = true;
            }
            last = at;
        }
        assert!(crossed && w.floor.place == h.under);
        assert_eq!(w.player.lives, lives);
        assert_eq!(w.player.vz, 0.);
        assert_eq!((w.player.owed, w.player.keys, w.toll), (1, 0, w.floor.toll + 1));
        assert!(w.lost.iter().any(|l| l.figure == stone), "a loose stone goes down the same shaft");
        assert_eq!(w.place_within(from, |w| w.lost.iter().filter(|l| l.figure == stone).count()), Some(0));
        assert!(water(&mut w) > wet, "the aperture is also open to water");
    }

    #[test]
    fn a_paid_stair_uses_saved_geometry_or_stays_shut() {
        let mut w = World::new(0, Delver::ALL[0]).with_breaks();
        let stair = w.floor.things.iter().position(|t| t.kind == ThingKind::Stairs).unwrap();
        let (from, to) = (w.floor.place, PlaceId::of(2, w.cycle));
        assert!(w.below_wakes());
        w.sim.links.firsts.retain(|f| f.0 != to);
        let i = w.floor.idx(w.floor.exit.0, w.floor.exit.1);
        let flags = w.floor.flags[i];
        w.floor.flags[i] |= SOLID;
        w.player.gems = w.toll;
        w.descend(Some(stair));
        assert_eq!((w.phase, w.floor.place, w.player.gems, w.player.owed), (Phase::Play, from, w.toll, 0));
        assert!(!w.links().joins(from, to));
        w.floor.flags[i] = flags;
        w.descend(Some(stair));
        assert_eq!((w.phase, w.floor.place, w.player.gems, w.player.owed), (Phase::Play, from, 0, 0));
        assert!(w.links().joins(from, to));
        let n = w.links().holes.len();
        assert!(w.stair_shaft(stair));
        assert_eq!(w.links().holes.len(), n);
    }

    #[test]
    fn generated_stair_shafts_have_landings() {
        let mut left = vec![];
        for seed in gem_asked::seeds(64) {
            let mut w = World::new(seed, Delver::ALL[0]).with_breaks();
            for depth in 1..=crate::tuning::FLOORS {
                if depth > 1 { w.lab_goes(depth); }
                let stair = w.floor.things.iter().position(|t| t.kind == ThingKind::Stairs).unwrap();
                let from = w.floor.place;
                let to = PlaceId::of(depth + 1, w.cycle);
                let n = w.links().holes.len();
                if w.stair_shaft(stair) {
                    let h = w.links().holes[n];
                    assert_eq!((h.over, h.under), (from, to), "seed {seed}, floor {depth}");
                    let lip = w.links().lie(to).local_of([0., 0., h.high()])[2];
                    w.place_within(to, |w| {
                        let f = &w.floor;
                        let [first, middle, last] = <[usize; 3]>::try_from(&f.opened[f.opened.len() - 3..]).unwrap();
                        assert!((EYE_H..=LEDGES.0).contains(&(lip - f.bed(first))), "seed {seed}, floor {depth}: unsafe landing");
                        for (i, j) in [(first, middle), (middle, last)] {
                            let go = f.feet(i, j);
                            assert!(matches!(go, crate::heights::Go::Walk) || matches!(go, crate::heights::Go::Drop(d) if d <= LEDGES.1),
                                "seed {seed}, floor {depth}: ledge is {go:?}");
                        }
                    }).unwrap();
                } else {
                    left.push((seed, depth));
                    assert_eq!(w.links().holes.len(), n, "seed {seed}, floor {depth}");
                    assert!(!w.links().awake().any(|p| p == to), "seed {seed}, floor {depth}");
                    assert!(!w.floor.things[stair].on, "seed {seed}, floor {depth}");
                }
            }
        }
        assert!(left.is_empty(), "seeds and floors with no shaft: {left:?}");
    }

    #[test]
    fn only_a_grain_inside_the_fine_throat_passes_between_floors() {
        let (mut w, tile) = World::lab_fine_bore().unwrap();
        let (x, y) = ((tile % w.floor.w as usize) as f32 + 0.53125, (tile / w.floor.w as usize) as f32 + 0.53125);
        assert_eq!(w.lab_bore_point(x, y, 0.15), None);
        let hole = *w.links().holes.iter().find(|h| h.over == w.floor.place).unwrap();
        let lip = w.links().lie(w.floor.place).local_of([0., 0., hole.high()])[2];
        w.grains.clear();
        w.lost.clear();
        w.mobs.clear();
        for px in [x, x + 0.0625] {
            let at = lip - w.floor.ground_at(px, y) - 0.02;
            w.grains.push(Grain::dust(px, y, at, (0., 0., -1.), Stuff::Sand, [90; 3]));
        }
        let mut crossed = Vec::new();
        w.lets_through(&mut crossed);
        let [Goes { to, what: Through::Grain(_), .. }] = crossed.as_slice() else { panic!("only the grain in the hole passes"); };
        assert_eq!(*to, hole.under);
        assert_eq!(w.grains.len(), 1);
        assert_eq!(w.grains[0].x, x + 0.0625);
    }

    #[test]
    fn a_saved_hole_cannot_run_off_the_floor() {
        let mut w = World::lab_shaft(3);
        assert!(World::resume(&w.save_exact()).is_some());
        w.sim.links.holes[0].w = i32::MAX;
        assert!(World::resume(&w.save_exact()).is_none());
    }

    /// All there is of the world but the places beside it, as bytes.
    fn told(w: &World) -> Vec<u8> { let mut o = Out::default(); w.put(&mut o); o.0 }

    /// Whoever is in the world does not notice that another place has gone on.
    #[test]
    fn a_place_with_nobody_in_it_changes_nothing_for_the_player() {
        let mut w = World::above(3, Delver::ALL[0]);
        w.set_stays(true);
        w.go_under(0);
        w.phase = Phase::Play;
        for _ in 0..60 { w.step(&Input { mx: 1., ..Default::default() }); }
        w.lab_wakes();
        let mut links = take(&mut w.sim.links);
        assert!(links.awake[0].floor.is_land());
        let (was, time) = (told(&w), w.time);
        let land = { let mut o = Out::default(); links.awake[0].put(&mut o); o.0 };
        for _ in 0..600 { w.time = time; w.goes_into(&mut links.awake[0], |w, _| w.step(&Input::default())); }
        w.time = time;
        // The dungeon is packed bit for bit as before; what of the weather is the land's went with the land.
        assert!(told(&w) == was, "{:?}", { let b = { let mut i = crate::pack::In::new(&was); World::get(&mut i).unwrap() }; w.save_differs(&b) });
        let now = { let mut o = Out::default(); links.awake[0].put(&mut o); o.0 };
        assert!(now != land, "and the land has gone on");
    }

    #[test]
    fn a_crown_killed_offscreen_rewards_the_first_actual_arrival() {
        use crate::data::Deed;
        use crate::tuning::{BOSS_REWARD, FLOORS};

        let mut w = World::new(0, Delver::ALL[0]).with_breaks();
        let mut chamber = World::lab_crown(w.seed, w.cycle);
        let id = chamber.floor.place;
        w.sim.links.awakens(chamber.place_lifts());
        let before = (w.player.gems, w.stats.taken, w.stats.kills);
        w.place_within(id, |w| {
            assert!(w.sim.nobody);
            for _ in 0..600 { w.boss(); }
            let b = w.boss.as_ref().unwrap();
            assert!(!b.warning && b.beat == 0, "the fight waits for somebody to arrive");

            let (x, y) = (b.x, b.y);
            w.crown_blasted(x - 1., y, crate::tuning::BOMB_RADIUS);
            assert!(w.events.iter().any(|e| e.kind == crate::Ev::Hit), "remote physical damage reaches the Crown");
            let at = w.mobs.iter().position(|m| m.kind == MobKind::Crown).unwrap();
            let mut m = w.mobs.remove(at);
            if m.mode != Mode::Dead { w.die(&mut m); }
            w.mobs.push(m);
            assert!(w.events.iter().any(|e| e.kind == crate::Ev::BossDead));
            assert!(w.arena.is_none());
            for _ in 0..600 { w.boss(); }
            assert_eq!(w.boss.as_ref().unwrap().hp, 0);
            assert_eq!(w.player.gems, 0);
            assert!(!w.deeds.contains(&Deed::Crowned));
            assert_ne!(w.phase, Phase::Won);
        }).unwrap();
        assert_eq!((w.player.gems, w.stats.taken, w.stats.kills), before);

        let mut w = World::resume(&w.save_exact()).expect("the empty chamber and its dead Crown are saved");
        let chamber = w.asleep.wakes(id).expect("the chamber is still there");
        w.sim.links.awakens(chamber);
        assert!(w.walks_over(FLOORS + 1));
        w.boss();
        let paid = (before.0 + BOSS_REWARD, before.1 + BOSS_REWARD, before.2 + 1);
        assert_eq!((w.player.gems, w.stats.taken, w.stats.kills), paid);
        assert!(w.deeds.contains(&Deed::Crowned));
        let mut w = World::resume(&w.save_exact()).expect("the reward is saved");
        for _ in 0..30 { w.boss(); }
        assert_eq!((w.player.gems, w.stats.taken, w.stats.kills), paid);
    }

    #[test]
    fn dry_heaps_feed_a_shaft_once_and_keep_what_cannot_land() {
        let mut w = World::lab_shaft(3);
        let hole = w.links().holes[0];
        let upper = w.links().lie(hole.over);
        let lower = w.links().lie(hole.under);
        let [dx, dy, lip] = upper.local_of([0., 0., hole.high()]);
        let [ox, oy, _] = off(&upper, &lower);
        let mut cells = hole.tiles().flat_map(|(x, y)| {
            let (x, y) = upper.under(x, y);
            w.pools.tile(x, y)
        }).filter_map(|at| {
            let (x, y) = w.pools.spot(at);
            let tile = w.pools.tile_of(at);
            (w.pools.place(at).is_none() && w.floor.tiles[tile] == Tile::Floor && w.floor.flags[tile] & SOLID == 0
                && w.floor.deck_over(tile).is_none() && w.floor.bare_at(x, y) < lip)
                .then_some([x, y])
        }).collect::<Vec<_>>();
        let mut places = w.place_within(hole.under, |w| {
            cells.retain(|&[x, y]| {
                let (x, y) = (x + ox, y + oy);
                assert!(w.floor.inside(x.floor() as i32, y.floor() as i32));
                let at = w.pools.cell(x, y);
                w.pools.place(at).is_none() && w.heap_room(at) >= 0.5
            });
            cells.into_iter()
        }).unwrap();
        let sand = places.next().expect("a dry fall with room at the foot");
        let gravel = places.next().expect("a second dry fall with room at the foot");
        let rim = [hole.x as f32 + dx - 0.125, hole.y as f32 + dy + 0.125];
        let s = Stuff::Sand;
        let g = Stuff::Gravel;
        // Less than a fluid drop, but an exact number of heap units.
        let small = 1. / 32.;
        let totals = |w: &World| [s, g].map(|stuff| w.pools.all_of(stuff));
        let broken = |w: &World| [s, g].map(|stuff| w.pools.gone(stuff, crate::flow::Why::Broken));
        let before = totals(&w);
        let sent = broken(&w);
        for ([x, y], stuff, deep) in [(sand, s, small), (gravel, g, 0.5), (rim, s, 0.25)] {
            let at = w.pools.cell(x, y);
            assert!(w.pools.place(at).is_none());
            w.pools.lay(at, stuff, deep, 14.);
        }
        let [sx, sy] = sand;
        let [gx, gy] = gravel;
        let [rx, ry] = rim;
        // The aligned destination cannot accept gravel yet.
        let below = w.place_within(hole.under, |w| {
            let at = w.pools.cell(gx + ox, gy + oy);
            w.pools.lay(at, Stuff::Water, 1., 14.);
            totals(w)
        }).unwrap();
        let pass = |w: &mut World| {
            let mut goes = vec![];
            w.lets_through(&mut goes);
            for g in goes { w.gives_over(g); }
        };
        for _ in 0..3 { pass(&mut w); }
        assert_eq!(w.pools.at(sx, sy), None, "dry sand leaves the shaft before saving");
        let mut w = World::resume(&w.save_exact()).expect("both sides of the transfer were saved");
        assert_eq!(w.pools.at(sx, sy), None);
        assert_eq!(w.pools.at(gx, gy), Some((g, 0.5)));
        assert_eq!(w.pools.at(rx, ry), Some((s, 0.25)));
        w.place_within(hole.under, |w| {
            assert_eq!(w.pools.at(sx + ox, sy + oy), Some((s, small)));
            assert_eq!(w.pools.all_of(g), below[1]);
            let at = w.pools.cell(gx + ox, gy + oy);
            let (_, deep) = w.pools.at(gx + ox, gy + oy).expect("water still blocks gravel");
            w.pools.lift(at, deep);
        }).unwrap();
        for _ in 0..3 { pass(&mut w); }
        assert_eq!(totals(&w), [before[0] + 0.25, before[1]]);
        assert_eq!(broken(&w), [sent[0] + small, sent[1] + 0.5]);
        for stuff in [s, g] { assert!((w.pools.all_of(stuff) - w.pools.owed(stuff)).abs() < 0.001); }
        w.place_within(hole.under, |w| {
            assert_eq!(totals(w), [below[0] + small, below[1] + 0.5]);
            for stuff in [s, g] { assert!((w.pools.all_of(stuff) - w.pools.owed(stuff)).abs() < 0.001); }
        }).unwrap();
    }

    /// A piece that is struck off over a hole is found below: whole, once, and no longer above.
    #[test]
    fn a_loose_piece_goes_through_once_and_whole() {
        let mut w = World::lab_two(5);
        w.mobs.clear();
        let hole = w.links().holes[0];
        let at = V(hole.x as f32 + 0.5, hole.y as f32 + 0.5, WELL + 0.6);
        let (figure, left) = drop_piece(&mut w, at);
        let count = |w: &mut World| [hole.over, hole.under].map(|p| w.place_within(p, |w| w.lost.iter().filter(|l| l.figure == figure).map(|l| l.body.left).sum::<u32>()).unwrap());
        let mut last = [left, 0];
        for n in 0..180 {
            w.step(&Input::default());
            let now = count(&mut w);
            assert_eq!(now[0] + now[1], left, "step {n}: {now:?}");
            assert!(now == last || now == [0, left], "step {n}: from {last:?} to {now:?}");
            last = now;
        }
        assert_eq!(last, [0, left]);
    }

    #[test]
    fn an_armed_bomb_keeps_its_fuse_through_a_live_opening() {
        let mut w = World::lab_two(5);
        w.mobs.clear();
        let hole = w.links().holes[0];
        let (x, y) = (hole.x as f32 + 0.5, hole.y as f32 + 0.5);
        let id = w.set_down(ThingKind::Bomb, x, y, 0);
        let fuse = 2.45;
        (w.floor.things[id].on, w.floor.things[id].t) = (true, fuse);
        w.goods_sent(id, WELL + 0.6, V(0., 0., -0.1), V::default());
        let mut arrived = None;
        for _ in 0..100 {
            w.step(&Input::default());
            arrived = w.place_within(hole.under, |w| {
                w.floor.things.iter().find(|t| crate::tossing::thrown_bomb(t) && t.on && !t.gone).map(|t| t.t)
            }).flatten();
            if arrived.is_some() { break; }
        }
        let left = arrived.expect("an armed bomb on the lower floor");
        assert!(left > 0.5 && left < fuse);
        assert!(w.floor.things[id].gone);
    }

    #[test]
    fn a_star_keeps_its_grains_and_thrower_through_a_generated_shaft() {
        let mut w = World::lab_shaft(3);
        assert_eq!(w.joins(Delver::ALL[1]), Some(1));
        let hole = w.links().holes[0];
        let (x, y) = (hole.x as f32 + 0.5, hole.y as f32 + 0.5);
        let id = w.set_down(ThingKind::Drop, x, y, 0);
        w.floor.things[id].n = crate::Item::ThrowingStar as i32;
        let here = w.links().lie(hole.over);
        let there = w.links().lie(hole.under);
        let height = here.local_of([0., 0., hole.high() - 0.2])[2] - w.floor.ground_at(x, y);
        let (v, spin) = (V(0.1, 0., -0.5), V(1., 0.2, 0.3));
        w.goods_sent(id, height, v, spin);
        let thrower = w.by(1, |w| w.party.feet());
        let k = w.lost.iter().position(|l| l.goods() == Some(id)).unwrap();
        let body = &mut w.lost[k];
        body.owner = thrower;
        let shard = body.shard.as_mut().unwrap();
        shard.sent_by_you();
        let i = crate::shards::held(&body.body).last().unwrap();
        body.body.drop(&plan(body.figure).slots[i], i);
        let left = body.body.left;
        let ground = w.floor.ground_at(x, y);
        let at = here.world_of([body.at.0, body.at.1, ground + body.at.2]);
        let turn = body.parts[0].turn;

        let mut goes = vec![];
        let k = w.links().awake.iter().position(|l| l.floor.place == hole.under).unwrap();
        let lower = w.sim.links.awake.remove(k);
        w.asleep.0.push(lower.into());
        let links = w.links().known();
        w.pieces_through(&links, &hole, &mut goes);
        assert_eq!(goes.len(), 1);
        assert!(w.floor.things[id].gone && !w.goes(id));
        w.gives_over(goes.pop().unwrap());

        let check = |w: &mut World| {
            w.place_within(hole.under, |w| {
                let mut stars = w.lost.iter().filter(|l| l.figure == Figure::ThrowingStar && l.goods().is_some());
                let star = stars.next().expect("the star has a body below");
                assert!(stars.next().is_none());
                let t = &w.floor.things[star.goods().unwrap()];
                assert!(!t.gone && t.n == crate::Item::ThrowingStar as i32);
                assert_eq!((star.owner, star.body.left), (thrower, left));
                assert!(!star.body.skin[i].held);
                assert_eq!((star.v, star.spin, star.parts[0].turn), (v, spin, turn));
                let at_now = there.world_of([star.at.0, star.at.1, star.at.2 + w.floor.ground_at(star.at.0, star.at.1)]);
                assert!(at_now.into_iter().zip(at).all(|(a, b)| (a - b).abs() < 1e-5), "{at_now:?} and {at:?}");
            }).expect("the star wakes its receiving floor");
        };
        check(&mut w);
        check(&mut World::resume(&w.save_exact()).expect("the star in flight and its thrower are saved"));
    }

    #[test]
    fn a_loose_star_clears_a_shaft_at_its_own_width() {
        let mut w = World::lab_shaft(3);
        let whole = w.links().holes[0];
        let fine = Hole::fine(whole.over, whole.under, (whole.x, whole.y), whole.at, [4, 4, 12, 12]);
        let (x, y) = fine.middle();
        let lie = w.links().lie(fine.over);
        let [a, b, low] = lie.local_of([x, y, fine.high() - 0.2]);
        let id = w.set_down(ThingKind::Drop, a, b, 0);
        w.floor.things[id].n = crate::Item::ThrowingStar as i32;
        w.goods_sent(id, low - w.floor.ground_at(a, b), V(0., 0., -1.), V::default());
        let k = w.lost.iter().position(|l| l.goods() == Some(id)).unwrap();
        assert!(fine.fits_piece(&lie, &w.lost[k]));
        assert!(!fine.fits_body(x, y, crate::tuning::PLAYER_R));

        let links = w.links().known();
        let mut goes = vec![];
        w.lost[k].goes_by(V(0.19, 0., 0.));
        assert!(!fine.fits_piece(&lie, &w.lost[k]));
        w.pieces_through(&links, &fine, &mut goes);
        assert!(goes.is_empty(), "the blade over the rim holds the star back");
        w.lost[k].goes_by(V(-0.19, 0., 0.));
        w.pieces_through(&links, &fine, &mut goes);
        assert_eq!(goes.len(), 1, "the star fits through the center");
        assert!(w.floor.things[id].gone);
    }

    fn drop_piece(w: &mut World, at: V) -> (Figure, u32) {
        let figure = Figure::Bonehand;
        let parts = plan(figure).slots.iter().map(|s| s.part as usize + 1).max().unwrap_or(0);
        let body = Body::of(figure, true, 0);
        let left = body.left;
        w.lost.push(Lost { id: 900, figure, body, parts: vec![Part { at, turn: R::ID }; parts], at, v: V(0., 0., 0.), spin: V(0., 0., 0.), rests: false, t: 0., owner: 7, suit: None, shard: None, wear: None, limp: None });
        (figure, left)
    }

    /// The upper floor keeps playing even where nobody is watching. Only the empty floor below may stand still.
    fn distant_drop(seats: usize) {
        let mut w = World::lab_shaft(3);
        let h = w.links().holes[0];
        let (x, y) = h.middle();
        for k in 1..seats { assert_eq!(w.joins(Delver::ALL[k]), Some(k)); }
        let far: Vec<_> = (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0)
            .map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5))
            .filter(|&(a, b)| (NEAR + 3. ..NEAR + 7.).contains(&(a - x).hypotenuse(b - y))).step_by(3).take(seats).collect();
        assert_eq!(far.len(), seats);
        for (k, (a, b)) in far.into_iter().enumerate() { w.by(k, |w| w.sets_down(a, b)); }
        // The generated floor can already contain loose pieces of a Bonehand.
        for place in [h.over, h.under] { w.place_within(place, |w| w.lost.retain(|l| l.figure != Figure::Bonehand)).unwrap(); }
        let (figure, left) = drop_piece(&mut w, V(x, y, WELL + 0.6));
        let lower = |w: &World| w.links().awake.iter().position(|l| l.floor.place == h.under).unwrap();
        let packed = |w: &World| { let mut out = Out::default(); w.links().awake[lower(w)].put(&mut out); out.0 };
        let (beat, air) = (w.links().awake[lower(&w)].sim.beat, w.links().turn);
        let mut below = None;
        let mut settled = false;
        for n in 0..360 {
            assert_eq!(w.everybody().count(), seats);
            for (k, p) in w.everybody() { assert!(p.stands() && w.at(k) == h.over && !w.links().near(h.over, p.x, p.y), "seat {k}, step {n}"); }
            w.step_party(&[Input::default(); 2][..seats]);
            let floor = &w.links().awake[lower(&w)];
            assert_eq!(floor.sim.beat, beat, "the whole empty floor ticked at {n}");
            assert!(w.links().beyond.is_empty() && w.links().turn == air);
            let count = |pieces: &[Lost]| pieces.iter().filter(|l| l.figure == figure).map(|l| l.body.left).sum::<u32>();
            let now = [count(&w.lost), count(&floor.lost)];
            assert!(now == [left, 0] && below.is_none() || now == [0, left], "step {n}: {now:?}");
            if now[1] == left {
                let piece = floor.lost.iter().find(|l| l.figure == figure).unwrap();
                let start = *below.get_or_insert(piece.at.2);
                if piece.rests { assert!(piece.at.2 < start, "no descent from {start}"); settled = true; break; }
            }
        }
        assert!(below.is_some(), "seed {}: the piece stayed upstairs with {seats} distant players", w.seed);
        assert!(settled, "seed {}: the piece hung below the shaft with {seats} distant players", w.seed);
        let still = packed(&w);
        for _ in 0..60 { w.step_party(&[Input::default(); 2][..seats]); }
        assert!(packed(&w) == still, "the empty floor kept working after landing");
    }

    #[test]
    fn a_bomb_bursts_on_an_empty_floor_far_from_both_delvers() {
        let mut w = World::lab_shaft(3);
        let hole = w.links().holes[0];
        let (x, y) = hole.middle();
        let far: Vec<_> = (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0)
            .map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5))
            .filter(|&(a, b)| (NEAR + 3. ..NEAR + 7.).contains(&(a - x).hypotenuse(b - y)) && !w.watery(a, b))
            .step_by(3).take(2).collect();
        assert_eq!(far.len(), 2);
        assert_eq!(w.joins(Delver::ALL[1]), Some(1));
        for (k, (x, y)) in far.into_iter().enumerate() { w.by(k, |w| w.sets_down(x, y)); }
        w.place_within(hole.under, |w| { let (x, y) = w.floor.start; w.lab_bomb(x, y); }).unwrap();
        let mut blasts = 0;
        for _ in 0..30 {
            for (k, p) in w.everybody() { assert!(p.stands() && w.at(k) == hole.over && !w.links().near(hole.over, p.x, p.y)); }
            w.step_party(&[Input::default(); 2]);
            blasts += w.links().beyond.iter().filter(|(id, e)| *id == hole.under && e.kind == Ev::Boom).count();
        }
        assert_eq!(blasts, 1, "the bomb bursts once on the floor that owns it");
    }

    #[test]
    fn a_loose_item_lands_out_of_sight_and_can_be_found_where_it_fell() {
        let mut w = World::lab_shaft(3);
        w.set_stays(true);
        let hole = w.links().holes[0];
        let (x, y) = hole.middle();
        let lower = |w: &World| w.links().awake.iter().position(|l| l.floor.place == hole.under).unwrap();
        let (a, b) = (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0)
            .map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5))
            .find(|&(a, b)| (NEAR + 3. ..NEAR + 7.).contains(&(a - x).hypotenuse(b - y)) && !w.watery(a, b)
                && !w.links().near(hole.over, a, b)).expect("an open place beyond the shaft");
        w.sets_down(a, b);

        let item = crate::Item::ThrowingStar as i32;
        let id = w.set_down(ThingKind::Drop, x, y, 0);
        w.floor.things[id].n = item;
        w.goods_sent(id, WELL + 0.6, V(0.35, 0., -0.3), V::default());
        let arrived = (0..120).find_map(|_| {
            w.step(&Input::default());
            let lower = &w.links().awake[lower(&w)];
            lower.floor.things.iter().find(|t| t.kind == ThingKind::Drop && t.n == item && !t.gone).map(|t| t.id)
        }).expect("the item reaches the generated room below while the delver is away");
        assert!(w.floor.things[id].gone && !w.goes(id));
        let in_flight = w.save_exact();
        for depth in [0, 3] {
            let mut w = World::resume(&in_flight).expect("the item in flight is saved");
            if depth != w.depth {
                w.lab_goes(depth);
                assert!(w.links().awake().any(|id| id == hole.under), "a moving item wakes the floor beyond the stair");
                w = World::resume(&w.save_exact()).expect("the moving item is still saved beyond the stair");
            }
            let here = w.floor.place;
            let beat = w.links().awake[lower(&w)].sim.beat;
            let mut moved = false;
            let start = w.links().awake[lower(&w)].lost.iter().find(|l| l.goods() == Some(arrived)).unwrap().at;
            let mut spot = None;
            for _ in 0..360 {
                w.step(&Input::default());
                assert_eq!(w.floor.place, here);
                assert!(!w.links().near(here, w.player.x, w.player.y));
                let l = &w.links().awake[lower(&w)];
                assert_eq!(l.sim.beat, beat, "settling the item does not tick the whole floor");
                let t = &l.floor.things[arrived];
                if let Some(body) = l.lost.iter().find(|l| l.goods() == Some(arrived)) {
                    assert_eq!((t.x, t.y), (body.at.0, body.at.1), "the item follows its body while nobody is there");
                    moved |= body.at.2 < start.2;
                } else {
                    assert!(!t.gone);
                    spot = Some((t.x, t.y));
                    break;
                }
            }
            let spot = spot.expect("the distant item finishes landing");
            assert!(moved, "the star fell after reload");
            let packed = |w: &World| { let mut out = Out::default(); w.links().awake[lower(w)].put(&mut out); out.0 };
            let still = packed(&w);
            for _ in 0..60 { w.step(&Input::default()); }
            assert!(packed(&w) == still, "the empty floor stays still once the item has landed");
            let landing = w.links().awake[lower(&w)].depth;
            let mut w = World::resume(&w.save_exact()).expect("the landed item is saved");
            if depth != 0 { assert!(w.asleep.places().any(|id| id == hole.under)); }
            w.lab_goes(landing);
            assert_eq!(w.floor.place, hole.under);
            let (f, at, _) = w.goods_lie(arrived).expect("the star can be picked up where it landed");
            assert_eq!(f, Figure::ThrowingStar);
            assert_eq!((at.0, at.1), spot);
            w.sets_down(spot.0, spot.1);
            let count = |w: &World| w.player.items.iter().filter(|&&i| i == crate::Item::ThrowingStar).count();
            let before = count(&w);
            w.use_target(crate::sim::Target::Thing(arrived));
            assert!(w.floor.things[arrived].gone);
            assert_eq!(count(&w), before + 1);
        }
    }

    #[test]
    fn falling_beds_settle_after_the_delver_leaves_a_shaft() {
        let mut w = World::lab_shaft(3);
        let hole = w.links().holes[0];
        let (x, y) = hole.middle();
        let lower = |w: &World| w.links().awake.iter().position(|l| l.floor.place == hole.under).unwrap();
        let packed = |w: &World| {
            let mut out = Out::default();
            w.links().awake[lower(w)].put(&mut out);
            out.0
        };
        let (of, before) = w.place_within(hole.under, |w| {
            let roof = (0..w.floor.tiles.len()).find(|&i| {
                let (x, y) = (i as i32 % w.floor.w, i as i32 / w.floor.w);
                w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0
                    && w.floor.room_at[i] >= 0 && !w.floor.roof_hole(i) && w.floor.door_at[i] < 0
                    && w.floor.deck_over(i).is_none() && w.floor.lining_at(i).is_none()
                    && w.pools.at(x as f32 + 0.5, y as f32 + 0.5).is_none()
            }).expect("a dry intact roof in the generated floor below");
            w.lost.clear();
            w.ground_learnt(roof, NearbyFloors::default());
            let (x, y) = (roof as i32 % w.floor.w, roof as i32 / w.floor.w);
            let of = w.floor.beds.over(x, y).first().expect("the generated roof has a bed").of;
            let before = w.pools.all_of(of.row().heaps);
            w.cave_roof_bitten(roof, 0.125);
            (of, before)
        }).unwrap();
        let (a, b) = (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0)
            .map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5))
            .find(|&(a, b)| (NEAR + 3. ..NEAR + 7.).contains(&(a - x).hypotenuse(b - y))).expect("a place away from the shaft");
        w.sets_down(a, b);
        assert!(!w.links().near(hole.over, a, b));

        let mut w = World::resume(&w.save_exact()).expect("the distant fallout is saved while it is still in the air");
        let fallen = &w.links().awake[lower(&w)];
        let (mut air, emitted, clocks) = (fallen.floor.beds.lumps.clone(), fallen.floor.beds.books(of).0,
            (fallen.sim.beat, fallen.pools.run.beat, fallen.dwell, w.links().turn));
        assert!(!air.is_empty() && emitted > 0);
        for n in 0..180 {
            w.step(&Input::default());
            let lower = &w.links().awake[lower(&w)];
            assert_eq!((lower.sim.beat, lower.pools.run.beat, lower.dwell, w.links().turn), clocks, "step {n}: an empty floor clock advanced");
            assert!(w.links().beyond.is_empty());
            assert_eq!(lower.floor.beds.books(of), (emitted, emitted));
            air = lower.floor.beds.lumps.clone();
            if air.is_empty() { break; }
        }
        assert!(air.is_empty(), "the material hung over the lower room");
        let lower_floor = &w.links().awake[lower(&w)];
        assert_eq!(lower_floor.floor.beds.given(of), emitted);
        let material = of.row().heaps;
        let got = lower_floor.pools.all_of(material) - before;
        assert!((got - emitted as f32 / (crate::beds::TILE as f32 * crate::tuning::heaps::HIGH)).abs() < 0.001,
            "the heap received {got} of {emitted} falling units");
        assert_eq!(lower_floor.pools.over(material), 0.);
        let still = packed(&w);
        for _ in 0..60 { w.step(&Input::default()); }
        assert!(packed(&w) == still, "the empty floor kept working after landing");
    }

    #[test]
    fn a_piece_crosses_a_distant_shaft_in_solo_play() { distant_drop(1); }
    #[test]
    fn a_piece_crosses_a_distant_shaft_in_party_play() { distant_drop(2); }
}
