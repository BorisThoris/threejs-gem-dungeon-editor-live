//! Ground that is broken through is a hole into the place that truly lies under it. Whoever and whatever is over it falls to where it would fall, and
//! sees and is seen on the way: `links` takes them through. Nobody is set down anywhere.
//!
//! Where a place lies in the world is worked out once, when somebody first comes there or asks what is under them, and is kept from then on
//! (`Links::lies`): what is dug later moves no floor.
//!
//! Between two floors there are two to six tiles of ground. Thin ground is thin because a hollow comes up under it from a room below, whose
//! roof is as thin there: there both go at once. Everywhere else one digs, a tile at a time, and over rock one digs on.

use gem_matter::same::Same;
use crate::lie::{Lie, Whole};
use crate::links::Hole;
use crate::map::*;
use crate::places::PlaceId;
use crate::scoops::BORE_STEPS;
use crate::state::*;
use gem_matter::V;
use gem_matter::same::Alike;
use crate::tuning::{FLOORS, building::ROOF_HEARD, ground::WHOLE, lie::CELLS, links::*};
use std::mem::take;

pub(crate) const BORE_COLUMNS: usize = crate::land::BORE_GRID.pow(2) as usize;

/// Work aimed at exposed shaft rock. Offscreen shocks keep the pressure
/// sampled during the impact until the destination floor is available again.
#[derive(Clone, Debug)]
pub(crate) enum BoreCut {
    Broad(f32),
    Shock(Box<[BoreShock; BORE_COLUMNS]>),
}

/// Quantized depth in the rock and the work available to act on other materials.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BoreShock { pub bite: u16, pub work: u16 }

/// What a digger finds where this column crosses a floor's level.
enum Shaft {
    Rock,
    Blocked,
    Room(Mouth),
}

#[derive(Clone, Copy)]
struct Mouth { place: PlaceId, at: (i32, i32), roof: f32 }

struct SurfaceMouth { mouth: Mouth, sill: f32, laid: bool }

/// Surviving roof pieces seen from the excavation above, in the upper floor's coordinates.
pub struct BoreRoof {
    pub pieces: Vec<crate::pieces::Piece>,
    pub exposed: [u16; crate::land::BORE_GRID as usize],
    pub lip: f32,
    mouth: Mouth,
    upper: (i32, i32),
    tile: usize,
    lower_tile: usize,
    level: f32,
}

impl BoreRoof {
    pub(crate) fn exposes(&self, x: f32, y: f32) -> bool {
        let grid = crate::land::BORE_GRID as f32;
        let (u, v) = (((x - self.upper.0 as f32) * grid).floor() as i32, ((y - self.upper.1 as f32) * grid).floor() as i32);
        (0..grid as i32).contains(&u) && self.exposed.get(v as usize).is_some_and(|row| row & (1 << u) != 0)
    }

    pub(crate) fn shot(&self, a: [f32; 3], v: [f32; 3], (from, to): (f32, f32)) -> Option<crate::pieces::RoofHit> {
        let mut nearest = to;
        let mut hit = None;
        let grid = crate::paving::TILE;
        for piece in &self.pieces {
            if let Some(mut q) = crate::pieces::laid_piece_hit(self.lower_tile, self.upper, self.level, piece, a, v, (from, nearest)) {
                nearest = q.along;
                q.grain[0] += (self.mouth.at.0 - self.upper.0) * grid;
                q.grain[1] += (self.mouth.at.1 - self.upper.1) * grid;
                q.bore = Some((self.mouth.place, self.tile));
                hit = Some(q);
            }
        }
        hit
    }
}

/// The lower room's remaining roof, expressed in the upper floor's heights.
struct BoreCap {
    at: (i32, i32),
    roof: f32,
    offset: f32,
    top: f32,
    pieces: Vec<crate::pieces::Piece>,
    natural: bool,
    chipped: bool,
}

impl BoreCap {
    fn of(f: &Floor, mouth: Mouth, offset: f32) -> Self {
        let (x, y) = mouth.at;
        let pieces = shaft_roof(f, mouth);
        let top = pieces.iter().fold(mouth.roof, |z, p| z.larger(p.to[2]));
        let tile = (y * f.w + x) as usize;
        let uncovered = !f.roof_hole(tile) && !f.beds.open(x, y) && f.deck_over(tile).is_none();
        let natural = uncovered && pieces.is_empty() && f.wild(x, y);
        let chipped = uncovered && (!f.walls.roof_top_cut(tile).is_empty() || !f.walls.roof_grain_cut(tile).is_empty());
        Self { at: mouth.at, roof: mouth.roof, offset, top, pieces, natural, chipped }
    }

    fn height(&self, z: f32) -> f32 { ((z + self.offset) * BORE_STEPS).ceil() / BORE_STEPS }
    fn sill(&self) -> f32 { self.height(self.top) }

    /// The whole excavation column needs clearance. A piece can overlap it
    /// without touching its center because the two materials use different grids.
    fn column_top(&self, u: i32, v: i32) -> Option<f32> {
        let grid = crate::land::BORE_GRID as f32;
        let x = self.at.0 as f32 + u as f32 / grid;
        let y = self.at.1 as f32 + v as f32 / grid;
        self.pieces.iter().filter(|p| p.from[0] < x + 1. / grid && p.to[0] > x
            && p.from[1] < y + 1. / grid && p.to[1] > y)
            .map(|p| p.to[2]).max_by(|a, b| a.against(b))
    }
    fn column(&self, u: i32, v: i32) -> f32 {
        self.height(self.column_top(u, v).map_or(self.roof, |z| self.roof.larger(z)))
    }
}

/// The biggest rectangle made entirely of cleared columns, still containing its old throat.
fn cleared_rectangle(rows: [u16; crate::land::BORE_GRID as usize], before: Option<[i32; 4]>) -> Option<[i32; 4]> {
    let mut best = None;
    let mut score = (0, 0);
    for top in 0..rows.len() {
        let mut common = u16::MAX;
        for (bottom, row) in rows.iter().enumerate().skip(top) {
            common &= row;
            if common == 0 { break; }
            let mut left = 0;
            while left < u16::BITS {
                left += (common as u32 >> left).trailing_zeros();
                if left >= u16::BITS { break; }
                let width = (common >> left).trailing_ones();
                let rect = [left as i32, top as i32, (left + width) as i32, bottom as i32 + 1];
                let high = (bottom + 1 - top) as u32;
                let next = (width * high, width.smaller(high));
                if next > score && before.is_none_or(|[u, v, a, b]| rect[0] <= u && rect[1] <= v && rect[2] >= a && rect[3] >= b) {
                    (best, score) = (Some(rect), next);
                }
                left += width;
            }
        }
    }
    best
}

impl Floor {
    /// What stops a shaft reaching this room before it can enter the air below.
    pub(crate) fn shaft_lined(&self, tile: usize) -> bool {
        self.lining_at(tile).is_some()
    }

    /// There is air to open into. An escape route from here is the digger's concern.
    fn shaft_landing(&self, tile: usize) -> bool {
        self.tiles[tile].open() && self.flags[tile] & SOLID == 0 && !self.shaft_lined(tile)
    }

    /// A floor that a cave can reach, and the underside where its paving begins.
    fn shaft_lip(&self, x: i32, y: i32) -> Option<(usize, f32)> {
        if !self.inside(x, y) { return None; }
        let i = (y * self.w + x) as usize;
        if self.tiles[i] != Tile::Floor || self.door_at[i] >= 0 || self.deck_over(i).is_some()
            || self.steps_in(i).is_some() || self.shaft_lined(i)
        { return None; }
        let sill = self.paving_in_tile(x, y).iter().fold(self.bed(i), |z, p| z.smaller(p.from[2]));
        Some((i, sill))
    }
}

/// A clear place to land in the Crown after cutting its roof.
fn crown_landing(floor: &Floor, at: usize) -> bool {
    floor.tiles[at] == Tile::Floor && floor.flags[at] & SOLID == 0
        && floor.room_at[at] >= 0 && floor.door_at[at] < 0
        && floor.deck_over(at).is_none() && floor.lining_at(at).is_none()
        && !floor.bottomless(at)
        && !floor.things.iter().any(|t| !t.gone && floor.idx(t.x, t.y) == at)
        && floor.reachable(false)[at]
}

/// Read a column against the room and the actual lining at this level.
fn shaft_column(f: &Floor, lie: Lie, (x, y): (i32, i32), depth: u32) -> Shaft {
    let q = lie.under(x, y);
    if !f.inside(q.0, q.1) { return Shaft::Rock; }
    let i = (q.1 * f.w + q.0) as usize;
    let lands = if depth > FLOORS { crown_landing(f, i) } else { f.shaft_landing(i) };
    if lands { Shaft::Room(Mouth { place: f.place, at: q, roof: f.ceil[i] }) }
    else if f.tiles[i] == Tile::Void && !f.shaft_lined(i) && f.built_in(q.0, q.1).is_none() { Shaft::Rock }
    else { Shaft::Blocked }
}

fn shaft_roof(f: &Floor, mouth: Mouth) -> Vec<crate::pieces::Piece> {
    let (x, y) = mouth.at;
    f.roof_pieces(x, y).into_iter().filter(|p| [x, y].into_iter().enumerate()
        .all(|(k, a)| p.from[k] < a as f32 + 1. && p.to[k] > a as f32)).collect()
}

impl World {
    /// Whether this last-floor column meets a walkable part of the Crown's roof.
    pub(crate) fn crown_roof(&mut self, tile: usize) -> bool {
        if self.depth != FLOORS || !self.breaks() || self.sim.nobody { return false; }
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        if self.floor.flags[tile] & SOLID != 0 || self.floor.shaft_lip(x, y).is_none() { return false; }

        let to = self.next_down(false);
        let id = PlaceId::of(to.depth, to.cycle);
        let mut drawn = None;
        if !self.links().lies.iter().any(|l| l.0 == id) {
            let crown = drawn.insert(Floor::crown_chamber(self.seed));
            self.lie_found(crown);
        }
        let (_, (x, y)) = self.ground_column(tile);
        let fits = |crown: &Floor| crown.inside(x, y) && crown_landing(crown, (y * crown.w + x) as usize);
        match self.existing_floor(to).or(drawn.as_ref()) {
            Some(crown) => fits(crown),
            None => fits(&Floor::crown_chamber(self.seed)),
        }
    }

    /// Where an edited floor is, whether or not its simulation is awake.
    fn shaft_floor(&self, id: PlaceId) -> Option<&Floor> {
        if self.floor.place == id { return Some(&self.floor); }
        self.links().awake.iter().find(|l| l.floor.place == id).map(|l| &l.floor).or_else(|| self.asleep.floor(id))
    }

    /// Which already surveyed floors can change the material visible from above.
    pub fn bore_roof_sources(&self) -> impl Iterator<Item = (crate::places::Which, u32, usize, Lie)> + '_ {
        (self.depth + 1..=FLOORS + 1).filter_map(|depth| {
            if !self.breaks() { return None; }
            let place = PlaceId::of(depth, self.cycle);
            let lie = self.links().lies.iter().find(|l| l.0 == place)?.1;
            let f = self.shaft_floor(place)?;
            Some((f.which(), f.walls.rev, f.opened.len(), lie))
        })
    }

    /// Derive the visible roof from the same resident pieces and height tests as excavation.
    /// A frame cannot survey or wake a floor that digging has yet to reach.
    pub fn exposed_bore_roofs(&self) -> impl Iterator<Item = (usize, BoreRoof)> + '_ {
        let f = &self.floor;
        let mut tiles: Vec<_> = f.walls.exposed_paving().chain(f.opened.iter().copied().filter(|&i| f.yard_backing(i))).collect();
        tiles.sort_unstable();
        tiles.dedup();
        tiles.into_iter().filter_map(|i| self.exposed_bore_roof(i).map(|roof| (i, roof)))
    }

    pub(crate) fn exposed_bore_roof(&self, tile: usize) -> Option<BoreRoof> {
        use crate::land::BORE_GRID;
        let f = &self.floor;
        if !self.breaks() || f.floor_hole(tile) || !f.tiles[tile].open() || !(f.excavated(tile) || f.yard_backing(tile)) { return None; }
        let here = self.lie_here()?;
        let (x, y) = (tile as i32 % f.w, tile as i32 / f.w);
        let at = here.over(x, y);
        let (room, mouth, lower) = (self.depth + 1..=FLOORS + 1).find_map(|depth| {
            let place = PlaceId::of(depth, self.cycle);
            let lie = self.links().lies.iter().find(|l| l.0 == place).map(|l| l.1);
            let floor = self.shaft_floor(place);
            match lie.zip(floor).map(|(lie, floor)| (lie, floor, shaft_column(floor, lie, at, depth))) {
                Some((_, _, Shaft::Rock)) => None,
                Some((lie, floor, Shaft::Room(mouth))) => Some(Some((floor, mouth, lie))),
                _ => Some(None),
            }
        })??;
        let shift = crate::links::off(&lower, &here);
        let cap = BoreCap::of(room, mouth, shift[2]);
        let bed = f.bed(tile);
        if cap.pieces.is_empty() || bed - 1. / CELLS as f32 > cap.sill() { return None; }
        let grid = BORE_GRID as f32;
        let port = f.shaft_port(tile, false);
        let exposed = std::array::from_fn(|v| (0..BORE_GRID).fold(0u16, |row, u| {
            let (px, py) = (x as f32 + (u as f32 + 0.5) / grid, y as f32 + (v as f32 + 0.5) / grid);
            let z = f.bore_bed_in(tile, px, py).unwrap_or(bed);
            if !port.is_some_and(|p| p.contains(px, py)) && z <= cap.column(u, v as i32) { row | (1 << u) } else { row }
        }));
        if exposed.iter().all(|&row| row == 0) { return None; }
        let lip = cap.roof + shift[2];
        let pieces = cap.pieces.into_iter().filter(|p| p.to[2] >= cap.roof).map(|mut p| {
            for k in 0..3 {
                p.from[k] += shift[k];
                p.to[k] += shift[k];
            }
            p
        }).collect();
        let lower_tile = (mouth.at.1 * room.w + mouth.at.0) as usize;
        Some(BoreRoof { pieces, exposed, lip, mouth, upper: (x, y), tile, lower_tile, level: room.roof_was(lower_tile) + shift[2] })
    }

    /// A roof grain reached from above is still owned by the surveyed room.
    pub(crate) fn shoot_bore_roof(&mut self, hit: crate::pieces::RoofHit, way: gem_matter::V, damage: i32) {
        use crate::land::BORE_GRID;
        let Some((place, tile)) = hit.bore else { return };
        let Some(roof) = self.exposed_bore_roof(tile).filter(|r| r.mouth.place == place) else { return };
        if !self.links().awake().any(|id| id == place)
            && let Some(lower) = self.asleep.wakes(place) { self.sim.links.awakens(lower); }
        if self.place_within(place, |world| world.chip_roof_shot(hit, way, damage)) != Some(true) { return; }
        let grid = BORE_GRID as f32;
        let bed = self.floor.bed(tile);
        let exposed = std::array::from_fn(|i| {
            let (u, v) = (i as i32 % BORE_GRID, i as i32 / BORE_GRID);
            if roof.exposed[v as usize] & (1 << u) == 0 { return None; }
            let (x, y) = (roof.upper.0 as f32 + (u as f32 + 0.5) / grid, roof.upper.1 as f32 + (v as f32 + 0.5) / grid);
            Some(self.floor.bore_bed_in(tile, x, y).unwrap_or(bed))
        });
        self.bore_after_roof_cut(tile, roof.mouth, exposed);
        let cap = self.bore_cap(roof.mouth);
        self.offer_fine_bore(tile, roof.mouth, &cap);
    }

    /// The upper floor's underside and top over a cave tile, in the cave's heights.
    pub(crate) fn cave_sill(&self, (x, y): (i32, i32), nearby: crate::links::NearbyFloors<'_>) -> Option<(f32, f32)> {
        if !self.breaks() || self.depth <= 1 { return None; }
        let upper = PlaceId::of(self.depth - 1, self.cycle);
        let a = self.links().lie(upper);
        let b = self.lie_here()?;
        let o = b.over(x, y);
        let (x, y) = a.under(o.0, o.1);
        let f = nearby.floor(upper).or_else(|| self.shaft_floor(upper))?;
        let (i, bottom) = f.shaft_lip(x, y)?;
        let dz = (a.nought - b.nought) as f32 / CELLS as f32;
        Some((bottom + dz, f.bed(i) + dz))
    }

    /// A cave has reached an occupied column of the world. Check the current geometry before changing either floor.
    pub(crate) fn open_cave_shaft(&mut self, under: PlaceId, tile: usize) {
        if !self.breaks() { return; }
        let Some(f) = self.shaft_floor(under) else { return };
        if !(2..=FLOORS).contains(&f.depth) || tile >= f.tiles.len() { return; }
        let q = (tile as i32 % f.w, tile as i32 / f.w);
        if !f.bed_roof(tile) || !f.beds.open(q.0, q.1) || !f.beds.over(q.0, q.1).is_empty() { return; }
        let over = PlaceId::of(f.depth - 1, self.cycle);
        let (a, b) = (self.links().lie(over), self.links().lie(under));
        let o = b.over(q.0, q.1);
        let (ux, uy) = a.under(o.0, o.1);
        let roof = f.ceil[tile] + b.nought as f32 / CELLS as f32;
        let Some(f) = self.shaft_floor(over) else { return };
        let Some((u, sill)) = f.shaft_lip(ux, uy) else { return };
        let sill = sill + a.nought as f32 / CELLS as f32;
        let ground = f.bed(u) + a.nought as f32 / CELLS as f32;
        let half = 0.5 / CELLS as f32;
        if roof < sill - half || roof > ground + half || f.floor_hole(u) { return; }
        // The last geological bed stops where the laid floor starts. An older cut may already include its volume.
        let paving = roof <= sill + 1. / crate::beds::TILE as f32;
        let at = (ground * CELLS as f32).floor() as i32;
        let high = at as f32 / CELLS as f32;
        for id in [over, under] {
            if let Some(l) = self.asleep.wakes(id) { self.sim.links.awakens(l); }
        }
        self.sim.links.holes.retain(|h| !(h.partial() && h.over == over && (h.x, h.y) == o));
        self.sim.links.holes.push(Hole { over, under, x: o.0, y: o.1, w: 1, h: 1, at });
        self.place_within(over, |w| {
            let deep = w.floor_breaks(u, high - a.nought as f32 / CELLS as f32 - WELL, paving, false);
            w.brink_goes(u, deep);
            w.emit(Ev::GroundGives, ux as f32 + 0.5, uy as f32 + 0.5, 0.);
            w.noise(ux as f32 + 0.5, uy as f32 + 0.5, ROOF_HEARD, true);
        });
        self.place_within(under, |w| {
            w.roof_breaks(q, high - b.nought as f32 / CELLS as f32 + OPEN, false);
            w.sim.links.bind_floor(&mut w.floor);
        });
    }
    /// Whether ground that gives way in this run opens onto what is under it. Then every place stays as it is left, or there would be nothing there.
    pub fn breaks(&self) -> bool { self.links().breaks }
    /// To be said before the first step. Said again it changes nothing, as a tape does that says it where it began.
    pub fn set_breaks(&mut self, on: bool) {
        if !on || self.breaks() { return; }
        if self.depth == 0 {
            (self.sim.links.breaks, self.ways.stays) = (true, true);
            // Keep the yard and its seed even where there is no safe way down but the stair.
            if !self.links().on() { self.shaft(true); }
        } else { *self = self.clone().with_breaks(); }
    }
    /// The same run with that switched on, begun again on the floor it is on.
    pub fn with_breaks(mut self) -> World {
        if self.depth == 0 { self.set_breaks(true); return self; }
        (self.sim.links.breaks, self.ways.stays) = (true, true);
        self.open(Floor::generate(self.seed, self.depth, Options::default()));
        self
    }

    /// Where a floor of this run lies, as it was drawn. Asked of the one that is here before anything is done to it.
    pub(crate) fn lie_found(&mut self, f: &Floor) -> Lie {
        let id = PlaceId::of(f.depth, self.cycle);
        if let Some(l) = self.links().lies.iter().find(|l| l.0 == id) { return l.1; }
        // A deep entrance may skip several floors. Draw each missing level only once, in order.
        let land = Floor::land(self.sky.seed);
        let over: Vec<_> = (1..f.depth).map(|d| Floor::generate(self.seed, d, Options::default())).collect();
        let mut whole = Whole::new(self.seed, &land);
        for g in over.iter().chain(std::iter::once(f)) {
            let at = PlaceId::of(g.depth, self.cycle);
            if let Some((_, l)) = self.links().lies.iter().find(|l| l.0 == at) { whole.puts(*l, g); }
            else { self.sim.links.lies.push((at, whole.hang(g))); }
        }
        self.sim.links.lies.sort_by_key(|l| l.0);
        self.sim.links.bind_floor(&mut self.floor);
        self.links().lie(id)
    }
    /// How far it is down to the roof of what lies under each tile of the place that is here, and to the ground there. Nothing: that is rock.
    pub(crate) fn hollows(&mut self, here: &Floor) -> Vec<Option<(f32, f32)>> {
        let next = Floor::generate(self.seed, here.depth + 1, Options::default());
        let (a, b) = (self.lie_found(here), self.lie_found(&next));
        let ways = next.reachable(false);
        (0..here.tiles.len() as i32).map(|i| {
            let (x, y) = (i % here.w, i / here.w);
            let q = { let o = a.over(x, y); b.under(o.0, o.1) };
            if !next.inside(q.0, q.1) { return None; }
            let j = (q.1 * next.w + q.0) as usize;
            let taken = || next.things.iter().any(|t| !t.gone && t.solid && (t.x as i32, t.y as i32) == q);
            let fits = next.tiles[j] == Tile::Floor && ways[j] && next.door_at[j] < 0 && next.flags[j] & SOLID == 0 && next.room_at[j] >= 0
                && matches!(next.rooms[next.room_at[j] as usize].kind, RoomKind::Normal | RoomKind::Start) && !taken();
            let top = here.ground[i as usize] + (a.nought - b.nought) as f32 / CELLS as f32;
            fits.then(|| (top - next.ceil[j], top - next.ground[j]))
        }).collect()
    }

    /// What once fell out of the hollows under the thin ground of the floor above lies where it came down: so much of it, and where, on this one.
    pub(crate) fn fell_out(&mut self, here: &Floor) -> Vec<(f32, f32, f32)> {
        let up = PlaceId::of(here.depth - 1, self.cycle);
        let b = self.lie_found(here);
        let a = self.links().lie(up);
        let above = if self.floor.place == up { Some(&self.floor) } else { self.asleep.floor(up) };
        let Some(f) = above else { return vec![] };
        let mut all: Vec<(i32, f32, f32, f32, f32)> = vec![];
        for t in f.things.iter().filter(|t| t.kind == ThingKind::Slab && !crate::ground::dug(t)) {
            let o = a.over(t.x as i32, t.y as i32);
            let q = b.under(o.0, o.1);
            if !here.inside(q.0, q.1) { continue; }
            let gap = f.ground[f.idx(t.x, t.y)] + (a.nought - b.nought) as f32 / CELLS as f32 - here.ceil[(q.1 * here.w + q.0) as usize];
            match all.iter_mut().find(|p| p.0 == t.n) { Some(p) => { p.1 += q.0 as f32 + 0.5; p.2 += q.1 as f32 + 0.5; p.3 += gap; p.4 += 1.; } None => all.push((t.n, q.0 as f32 + 0.5, q.1 as f32 + 0.5, gap, 1.)) }
        }
        all.into_iter().map(|(_, x, y, gap, n)| (x / n, y / n, gap.smaller(SPILT))).collect()
    }
    pub(crate) fn heaps_under(&mut self, all: &[(f32, f32, f32)]) {
        for &(x, y, much) in all { self.flow_lays(gem_matter::Stuff::Earth, x, y, much * (crate::tuning::wet::CELLS * crate::tuning::wet::CELLS) as f32, f32::MAX, HEAPED); }
        if !all.is_empty() { self.heaps_rest(); }
    }

    /// The floor below as whoever takes the stair would find it, awake from now on. Says whether there is one.
    pub(crate) fn below_wakes(&mut self) -> bool {
        self.below_fits(|_, _| Some(())).is_some()
    }

    /// Survey the actual floor before keeping it awake. A failed fit leaves the arrival to the stair.
    pub(crate) fn below_fits<T>(&mut self, fit: impl FnOnce(&Self, &Floor) -> Option<T>) -> Option<T> {
        self.level_fits(self.depth + 1, |w, f, _| fit(w, f))
    }

    fn level_fits<T>(&mut self, depth: u32, fit: impl FnOnce(&Self, &Floor, Lie) -> Option<T>) -> Option<T> {
        if !self.breaks() || depth <= self.depth || depth > FLOORS + 1 { return None; }
        let to = PlaceId::of(depth, self.cycle);
        if let Some(l) = self.links().awake.iter().find(|l| l.floor.place == to) { return fit(self, &l.floor, self.links().lie(to)); }
        if let Some(f) = self.asleep.floor(to) {
            let fitted = fit(self, f, self.links().lie(to))?;
            if let Some(l) = self.asleep.wakes(to) { self.sim.links.awakens(l); }
            return Some(fitted);
        }
        if depth > FLOORS && self.sim.nobody { return None; }
        // What is known of it already goes along to whoever makes it, and those who are awake stay here meanwhile.
        let awake = take(&mut self.sim.links.awake);
        // The Crown is drawn directly. Keep the final stair's next-cycle preparation.
        let below = if depth == self.depth + 1 && depth <= FLOORS { take(&mut self.sim.below) } else { Default::default() };
        let mut b = self.clone();
        self.sim.links.awake = awake;
        b.sim.below = below;
        b.sim.links.holes.clear();
        b.player.owed = 0;
        if self.depth == 0 { b.ways.by = 0; }
        b.arrives(self.depth, depth);
        let fitted = fit(self, &b.floor, b.links().lie(to))?;
        self.sim.links.lies.clone_from(&b.sim.links.lies);
        let first = b.odds.clone();
        self.sim.links.awakens(b.place_lifts());
        if self.depth == 0 && depth == 1 && self.ways.dives == 0 { self.sim.links.first = Some(first.into()); }
        else { self.sim.links.firsts.push((to, first)); }
        Some(fitted)
    }

    /// The top of the first room's roof in this column, including below uninterrupted country rock.
    pub(crate) fn surface_sill(&mut self, tile: usize, nearby: crate::links::NearbyFloors<'_>) -> Option<f32> {
        self.surface_mouth(tile, nearby).map(|m| m.sill)
    }

    fn surface_mouth(&mut self, tile: usize, nearby: crate::links::NearbyFloors<'_>) -> Option<SurfaceMouth> {
        if !self.breaks() || !self.floor.is_country() || self.floor.ceil[tile] < crate::land::SKY { return None; }
        let to = PlaceId::of(1, self.cycle);
        if !self.links().lies.iter().any(|&(p, _)| p == to) {
            let seed = self.seed;
            let land = Floor::land(self.sky.seed);
            let f = if let Some(f) = nearby.floor(to) { f } else { self.below()? };
            let lie = Whole::new(seed, &land).hang(f);
            self.sim.links.lies.push((to, lie));
        }
        let (world, _) = self.ground_column(tile);
        let lie = self.links().lie(to);
        let next = self.next_down(false);
        let f = match nearby.floor(to).or_else(|| self.existing_floor(next)) {
            Some(f) => f,
            None => self.below()?,
        };
        match shaft_column(f, lie, world, 1) {
            Shaft::Room(mouth) => {
                let i = (mouth.at.1 * f.w + mouth.at.0) as usize;
                if f.tiles[i] != Tile::Floor || f.door_at[i] >= 0 { return None; }
                let over = crate::tuning::beds::ROOF as f32 / crate::beds::TILE as f32;
                return Some(SurfaceMouth { mouth, sill: mouth.roof + lie.nought as f32 / CELLS as f32 + over, laid: false });
            }
            Shaft::Blocked => return None,
            Shaft::Rock => {}
        }
        let here = self.links().lie(self.floor.place);
        for depth in 2..=FLOORS + 1 {
            let at = PlaceId::of(depth, self.cycle);
            let survey = |f: &Floor, lie: Lie| {
                match shaft_column(f, lie, world, depth) {
                    Shaft::Room(mouth) => {
                        let offset = (lie.nought - here.nought) as f32 / CELLS as f32;
                        let cap = BoreCap::of(f, mouth, offset);
                        Some(Some(SurfaceMouth { mouth, sill: cap.sill(), laid: !cap.pieces.is_empty() || cap.chipped }))
                    }
                    Shaft::Blocked => None,
                    Shaft::Rock => Some(None),
                }
            };
            let found = if let Some(f) = nearby.floor(at).or_else(|| self.shaft_floor(at)) {
                survey(f, self.links().lie(at))
            } else if !self.sim.nobody {
                self.level_fits(depth, |_, f, lie| Some(survey(f, lie)))?
            } else { return None; };
            if let Some(found) = found? { return Some(found); }
        }
        None
    }

    /// A hand clears ground up to its roof, then cuts the laid material at the strike.
    pub(crate) fn yard_pick(&mut self, tile: usize, x: f32, y: f32, by: f32, radius: f32) -> Option<&'static str> {
        let surface = self.surface_mouth(tile, Default::default());
        let laid = surface.as_ref().is_some_and(|m| m.laid);
        let sill = surface.map(|m| m.sill);
        if laid && sill.is_some_and(|z| self.floor.bed(tile) <= z) {
            if !self.floor.excavated(tile) { self.floor.walls.paving_keeps(tile, false, vec![]); }
            self.bore_impact(tile, x, y, by, radius)
        } else {
            self.yard_bed_hewn(tile, by, sill, !laid)
        }
    }

    /// A blast in a cleared courtyard pit can reach the laid roof surveyed below it.
    pub(crate) fn yard_roof_for_blast(&mut self, tile: usize, nearby: crate::links::NearbyFloors<'_>) -> bool {
        self.floor.yard_backing(tile)
            && (self.floor.excavated(tile) || self.surface_mouth(tile, nearby).is_some_and(|m| m.laid))
    }

    /// Surface excavation has reached a built roof.
    pub(crate) fn surface_opens(&mut self, tile: usize) -> bool {
        if self.sim.nobody {
            self.sim.surface_openings.push(tile);
            return true;
        }
        self.open_surface_shaft(tile)
    }

    pub(crate) fn open_surface_shaft(&mut self, tile: usize) -> bool {
        let (x, y) = ((tile % self.floor.w as usize) as f32 + 0.5, (tile / self.floor.w as usize) as f32 + 0.5);
        if self.links().hole_at(self.floor.place, x, y) { return false; }
        let Some(SurfaceMouth { mouth: surveyed, sill, .. }) = self.surface_mouth(tile, Default::default()) else { return false };
        if self.floor.bed(tile) - sill >= gem_matter::GRAIN / 4. { return false; }
        let Some(mouth) = self.shaft_below(tile).filter(|m| m.place == surveyed.place && m.at == surveyed.at) else { return false };
        if mouth.place == PlaceId::of(1, self.cycle) {
            if !self.opens_up(tile, false, mouth) { return false; }
        } else {
            let cap = self.bore_cap(mouth);
            if !self.finish_bore(tile, mouth, &cap) { return false; }
        }
        self.emit(Ev::GroundGives, x, y, 0.);
        self.noise(x, y, ROOF_HEARD, true);
        true
    }
    /// For whoever opens a floor, with whatever: these tiles of the place that is here are open from now on, with all that stood and lay on them, onto
    /// what truly lies under them. `through`: the way down is dug already, as under a hatch, so it is open however deep; without it a tile
    /// that has more than a floor's worth of rock under it is a pit, and one digs on: asked again, it is that much deeper, or open. How many of them are holes now. None where this run's
    /// floors do not break, and then nothing has changed.
    pub(crate) fn floor_opens(&mut self, tiles: &[usize], through: bool) -> usize {
        if !self.breaks() || self.depth == 0 || self.over_the_gap() || self.sim.nobody { return 0; }
        let mut open = 0;
        for &tile in tiles {
            let (x, y) = ((tile as i32 % self.floor.w) as f32 + 0.5, (tile as i32 / self.floor.w) as f32 + 0.5);
            if !self.floor.tiles[tile].open() || self.floor.floor_hole(tile) { continue; }
            match self.shaft_below(tile) {
                Some(mouth) if self.floor.excavated(tile) || mouth.place != PlaceId::of(self.depth + 1, self.cycle) => {
                    if !self.floor.walls.paving_gone(tile) { self.expose_bore(tile); }
                    match self.cut_bore(tile, WHOLE, mouth) {
                        Ok(true) => open += 1,
                        Ok(false) => {}
                        Err(why) => self.say(why),
                    }
                }
                Some(mouth) if self.opens_up(tile, through, mouth) => open += 1,
                _ if !self.floor.walls.paving_gone(tile) => {
                    self.floor.tall = true;
                    self.floor.walls.paving_forget(tile, false);
                    self.floor.sink(tile, WHOLE);
                }
                _ => continue,
            }
            self.sim.dirty = true;
            self.emit(Ev::GroundGives, x, y, 0.);
            self.noise(x, y, ROOF_HEARD, true);
        }
        open
    }
    /// Where the place that is here lies among all the others. Nothing until somebody has asked what is under it.
    pub fn lie_here(&self) -> Option<Lie> { self.links().lies.iter().find(|l| l.0 == self.floor.place).map(|l| l.1) }
    /// The world column and the tile it meets on the next floor. The two floor plans
    /// have different origins. Inspecting the rock and breaking through must agree.
    pub(crate) fn ground_column(&self, tile: usize) -> ((i32, i32), (i32, i32)) {
        let local = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        if !self.breaks() { return (local, local); }
        let world = self.links().lie(self.floor.place).over(local.0, local.1);
        let below = self.links().lie(PlaceId::of(self.depth + 1, self.cycle));
        (world, below.under(world.0, world.1))
    }
    /// The ground gives way into the first air in its column. A floor that has no work
    /// in this column is country rock, which can be dug through to a lower floor.
    fn shaft_below(&mut self, tile: usize) -> Option<Mouth> {
        if !self.below_wakes() { return None; }
        let a = self.links().lie(self.floor.place);
        let o = a.over(tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        for depth in self.depth + 1..=FLOORS + 1 {
            let column = self.level_fits(depth, |_, f, lie| Some(shaft_column(f, lie, o, depth)));
            match column {
                Some(Shaft::Rock) => continue,
                Some(Shaft::Room(mouth)) => return Some(mouth),
                _ => return None,
            }
        }
        None
    }

    fn opens_up(&mut self, tile: usize, hollow: bool, mouth: Mouth) -> bool {
        let a = self.links().lie(self.floor.place);
        let b = self.links().lie(mouth.place);
        let ground = self.floor.ground[tile] + a.nought as f32 / CELLS as f32;
        let roof = mouth.roof + b.nought as f32 / CELLS as f32;
        if ground - roof > WHOLE + 0.15 && !hollow { return false; }
        // One is through half way between the two.
        let at = ((ground + roof) * 0.5 * CELLS as f32).floor() as i32;
        self.link_shaft(tile, mouth, at, true, true);
        true
    }

    pub(crate) fn has_deep_shaft_target(&mut self, tile: usize) -> bool {
        self.breaks() && self.depth < FLOORS && !self.sim.nobody
            && self.shaft_below(tile).is_some_and(|m| m.place != PlaceId::of(self.depth + 1, self.cycle))
    }

    fn expose_bore(&mut self, tile: usize) {
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let laid = self.floor.paving_in_tile(x, y);
        let top = self.floor.bed(tile);
        let base = laid.iter().fold(top, |z, p| z.smaller(p.from[2]));
        self.floor.walls.paving_keeps(tile, false, vec![]);
        if !laid.is_empty() {
            self.floor.sink(tile, top - (base * BORE_STEPS).ceil() / BORE_STEPS);
            self.paving_falls(tile, top, &laid);
        }
        self.sim.dirty = true;
    }

    pub(crate) fn bore_bitten(&mut self, tile: usize, by: f32) -> Option<&'static str> {
        self.bore_works(tile, BoreCut::Broad(by))
    }

    pub(crate) fn bore_works(&mut self, tile: usize, cut: BoreCut) -> Option<&'static str> {
        if self.sim.nobody {
            self.sim.bore_cuts.push((self.floor.place, tile, cut));
            return None;
        }
        self.cut_exposed_bore(tile, cut)
    }

    pub(crate) fn cut_exposed_bore(&mut self, tile: usize, cut: BoreCut) -> Option<&'static str> {
        if self.floor.floor_hole(tile) { return None; }
        if !self.floor.excavated(tile) {
            if !matches!(cut, BoreCut::Shock(_)) || !self.yard_roof_for_blast(tile, Default::default()) { return None; }
            self.floor.walls.paving_keeps(tile, false, vec![]);
        }
        let Some(mouth) = self.shaft_below(tile) else { return Some("The rock holds against the blow."); };
        match cut {
            BoreCut::Broad(by) => self.cut_bore(tile, by, mouth).err(),
            BoreCut::Shock(bites) => self.bore_shock(tile, &bites, mouth).err(),
        }
    }

    /// Take out a level slice only as far as the weakest part of the footprint permits,
    /// then take the remaining pressure out of individual columns.
    fn bore_shock(&mut self, tile: usize, shocks: &[BoreShock; BORE_COLUMNS], mouth: Mouth) -> Result<(), &'static str> {
        use crate::land::BORE_GRID;
        let cap = self.bore_cap(mouth);
        let sill = cap.sill();
        let grid = BORE_GRID as f32;
        let (x, y) = ((tile % self.floor.w as usize) as f32, (tile / self.floor.w as usize) as f32);
        let bed = self.floor.bed(tile);
        let mut targets = Vec::with_capacity(BORE_COLUMNS);
        let mut high = sill;
        let mut roof_work = [0.; BORE_COLUMNS];
        for (i, &shock) in shocks.iter().enumerate() {
            let (u, v) = (i as i32 % BORE_GRID, i as i32 / BORE_GRID);
            let from = self.floor.bore_bed_in(tile, x + (u as f32 + 0.5) / grid, y + (v as f32 + 0.5) / grid).unwrap_or(bed);
            let bite = shock.bite as f32 / BORE_STEPS;
            let target = from - bite;
            let stop = if target < sill { cap.column(u, v) } else { sill };
            high = high.larger(target.larger(stop));
            if bite > 0. {
                targets.push([u, v, (target.larger(stop) * BORE_STEPS).ceil() as i32]);
                let spent = (from - stop).larger(0.);
                roof_work[i] = shock.work as f32 / BORE_STEPS * (1. - spent / bite).larger(0.);
            }
        }
        self.bore_rock(tile, (high * BORE_STEPS).ceil() / BORE_STEPS)?;
        if cap.pieces.is_empty() && self.finish_bore(tile, mouth, &cap) { return Ok(()); }
        let limit = ((self.floor.bed(tile) - 1. / CELLS as f32) * BORE_STEPS).ceil() as i32;
        for target in &mut targets { target[2] = target[2].larger(limit); }
        let rock_cut = self.bore_pockets_cut(tile, &targets);
        let roof_cut = roof_work.iter().any(|&work| work > 0.) && self.bore_laid_face(tile, mouth, &cap, |i, _, _, of| {
            let by = roof_work[i] / crate::masonry::blast_stands(of);
            (by / gem_matter::GRAIN).floor() as i32
        });
        if roof_cut {
            let cap = self.bore_cap(mouth);
            self.offer_fine_bore(tile, mouth, &cap);
            self.mounds_lie();
        } else if rock_cut? {
            self.offer_fine_bore(tile, mouth, &cap);
            self.mounds_lie();
        }
        Ok(())
    }

    /// Cut one point in the lab so comparisons can reproduce the same geometry.
    pub(crate) fn bore_point_bitten(&mut self, tile: usize, x: f32, y: f32, by: f32) -> Option<&'static str> {
        self.bore_impact(tile, x, y, by, 0.)
    }

    /// The center can get one survey step ahead of its apron. Keep widening the cut
    /// inside the strike before another broad excavation moves the whole bed.
    pub(crate) fn bore_impact(&mut self, tile: usize, x: f32, y: f32, by: f32, radius: f32) -> Option<&'static str> {
        use crate::land::BORE_GRID;
        if by <= 0. || self.floor.floor_hole(tile) { return None; }
        let Some(mouth) = self.shaft_below(tile) else { return Some("The rock holds against the blow."); };
        let cap = self.bore_cap(mouth);
        let bed = self.floor.bed(tile);
        // Keep the strongest part on the column hit, even at its edge.
        let hit = |p: f32| ((p * BORE_GRID as f32).floor() + 0.5) / BORE_GRID as f32;
        let contact = (x, y);
        let (x, y) = (hit(x), hit(y));
        let mut cut = match self.bore_face_cut(tile, (x, y), by, radius, &cap) {
            Ok(cut) => cut,
            Err(why) => return Some(why),
        };
        if cut { self.offer_fine_bore(tile, mouth, &cap); }
        else if self.bore_laid_impact(tile, mouth, &cap, contact, by, radius) {
            let opened = self.bore_cap(mouth);
            self.offer_fine_bore(tile, mouth, &opened);
            cut = true;
        }
        for b in (y - radius).floor() as i32..=(y + radius).floor() as i32 {
            for a in (x - radius).floor() as i32..=(x + radius).floor() as i32 {
                if !self.floor.inside(a, b) { continue; }
                let i = (b * self.floor.w + a) as usize;
                if i == tile || !self.floor.excavated(i) || self.floor.floor_hole(i) || self.floor.heaps.on(i)
                    || self.floor.deck_over(i).is_some() || (self.floor.bed(i) - bed).abs() >= radius
                { continue; }
                // A diagonal cannot be worked through the corners of two solid walls.
                if a != x.floor() as i32 && b != y.floor() as i32
                    && !self.floor.tile(a as f32 + 0.5, y).open() && !self.floor.tile(x, b as f32 + 0.5).open()
                { continue; }
                let Some(other) = self.shaft_below(i) else { continue; };
                let cap = self.bore_cap(other);
                if let Ok(true) = self.bore_face_cut(i, (x, y), by, radius, &cap) {
                    self.offer_fine_bore(i, other, &cap);
                    cut = true;
                }
            }
        }
        if cut {
            self.mounds_lie();
            None
        } else if !cap.pieces.is_empty() {
            if self.floor.bed(tile) <= cap.sill() { return Some("The roof holds against the blow."); }
            let target = ((self.floor.bed(tile) - by) * BORE_STEPS).ceil() / BORE_STEPS;
            self.bore_rock(tile, target.larger(cap.sill())).err()
        } else { self.cut_bore(tile, by, mouth).err() }
    }

    fn bore_laid_impact(&mut self, tile: usize, mouth: Mouth, cap: &BoreCap, (x, y): (f32, f32), by: f32, radius: f32) -> bool {
        use gem_matter::{GRAIN, Stuff};
        let (lx, ly) = (mouth.at.0 as f32 + x.fract(), mouth.at.1 as f32 + y.fract());
        let radius = radius.larger(GRAIN * 0.71);
        self.bore_laid_face(tile, mouth, cap, |_, px, py, of| {
            let d2 = (px - lx) * (px - lx) + (py - ly) * (py - ly);
            if d2 >= radius * radius { return 0; }
            let work = by * (1. - d2 / (radius * radius)) * crate::masonry::stands(Stuff::Stone) / crate::masonry::stands(of);
            (work / GRAIN).ceil().smaller(crate::paving::CHIP_DEPTH as f32) as i32
        })
    }

    fn bore_laid_face(&mut self, tile: usize, mouth: Mouth, cap: &BoreCap,
        work: impl Fn(usize, f32, f32, gem_matter::Stuff) -> i32) -> bool {
        use crate::land::BORE_GRID;
        if cap.pieces.is_empty() { return false; }
        let grid = BORE_GRID as f32;
        let (a, b) = ((tile % self.floor.w as usize) as f32, (tile / self.floor.w as usize) as f32);
        let bed = self.floor.bed(tile);
        let cell = |i: usize| (i as i32 % BORE_GRID, i as i32 / BORE_GRID);
        let exposed: [Option<f32>; BORE_COLUMNS] = std::array::from_fn(|i| {
            let (u, v) = cell(i);
            let (cx, cy) = (a + (u as f32 + 0.5) / grid, b + (v as f32 + 0.5) / grid);
            let z = self.floor.bore_bed_in(tile, cx, cy).unwrap_or(bed);
            let face = cap.column_top(u, v).map(|p| cap.height(p.larger(cap.roof)))?;
            (z <= face).then_some(z)
        });
        if exposed.iter().all(Option::is_none) { return false; }
        let at = |p: f32, q: i32| ((p - q as f32) * grid).floor() as i32;
        let way = self.player.face;
        let cut = self.place_within(mouth.place, |w| w.cut_roof_top(mouth.at, |px, py, z, of| {
            let (u, v) = (at(px, mouth.at.0), at(py, mouth.at.1));
            let i = (v * BORE_GRID + u) as usize;
            // The rock ends at the original ceiling. A beam can still be struck below that lip.
            if exposed[i].is_none_or(|top| top > cap.height(z.larger(cap.roof))) { return 0; }
            work(i, px, py, of)
        }, way)).unwrap_or(false);
        if !cut { return false; }

        self.bore_after_roof_cut(tile, mouth, exposed);
        true
    }

    fn bore_after_roof_cut(&mut self, tile: usize, mouth: Mouth, exposed: [Option<f32>; BORE_COLUMNS]) {
        use crate::land::BORE_GRID;
        let after = self.bore_cap(mouth);
        let bed = self.floor.bed(tile);
        let cell = |i: usize| (i as i32 % BORE_GRID, i as i32 / BORE_GRID);
        let limit = ((bed - 1. / CELLS as f32) * BORE_STEPS).ceil() as i32;
        let deeper: Vec<_> = exposed.into_iter().enumerate().filter_map(|(i, was)| {
            let (u, v) = cell(i);
            let z = ((after.column(u, v) * BORE_STEPS) as i32).larger(limit);
            (z as f32 / BORE_STEPS < was?).then_some([u + BORE_GRID, v, z])
        }).collect();
        if !deeper.is_empty() {
            if !self.floor.excavated(tile) { self.floor.walls.paving_keeps(tile, false, vec![]); }
            self.bore_pockets_remember(tile, deeper);
            self.flow_wake_paving(tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        }
    }

    fn bore_face_cut(&mut self, tile: usize, (x, y): (f32, f32), by: f32, radius: f32, cap: &BoreCap) -> Result<bool, &'static str> {
        use crate::land::BORE_GRID;
        let grid = BORE_GRID as f32;
        let bed = self.floor.bed(tile);
        let limit = bed - 1. / CELLS as f32;
        let sill = cap.sill();
        let (a, b) = ((tile % self.floor.w as usize) as i32, (tile / self.floor.w as usize) as i32);
        let cells = |p: f32, at: i32| {
            let from = ((p - radius) * grid).floor() as i32 - at * BORE_GRID;
            let to = ((p + radius) * grid).floor() as i32 - at * BORE_GRID;
            from.max(0)..=to.smaller(BORE_GRID - 1)
        };
        let mut targets = Vec::new();
        for v in cells(y, b) { for u in cells(x, a) {
            let (cx, cy) = (a as f32 + (u as f32 + 0.5) / grid, b as f32 + (v as f32 + 0.5) / grid);
            let d2 = (cx - x) * (cx - x) + (cy - y) * (cy - y);
            let pressure = if d2 == 0. { 1. } else { (1. - d2 / (radius * radius)).larger(0.) };
            let from = self.floor.bore_bed_in(tile, cx, cy).unwrap_or(bed);
            let target = (from - by * pressure * pressure).larger(limit);
            let target = if target >= sill { target } else { target.larger(cap.column(u, v)) };
            let target = (target * BORE_STEPS).ceil();
            if target < from * BORE_STEPS { targets.push([u, v, target as i32]); }
        } }
        if targets.is_empty() { return Ok(false); }
        self.bore_pockets_cut(tile, &targets)
    }

    fn bore_cap(&self, mouth: Mouth) -> BoreCap {
        let a = self.links().lie(self.floor.place);
        let b = self.links().lie(mouth.place);
        let offset = (b.nought - a.nought) as f32 / CELLS as f32;
        let lower = self.shaft_floor(mouth.place).expect("the surveyed room is awake");
        BoreCap::of(lower, mouth, offset)
    }

    fn cut_bore(&mut self, tile: usize, by: f32, mouth: Mouth) -> Result<bool, &'static str> {
        let cap = self.bore_cap(mouth);
        let target = ((self.floor.bed(tile) - by) * BORE_STEPS).ceil() / BORE_STEPS;
        self.bore_rock(tile, target.larger(cap.sill()))?;
        Ok(self.finish_bore(tile, mouth, &cap))
    }

    fn finish_bore(&mut self, tile: usize, mouth: Mouth, cap: &BoreCap) -> bool {
        if self.floor.bed(tile) > cap.sill() { return false; }
        let at = (cap.top * CELLS as f32).floor() as i32 + self.links().lie(mouth.place).nought;
        self.link_shaft(tile, mouth, at, false, cap.top > mouth.roof);
        true
    }

    /// Expose a clear patch of ceiling without taking out the material around it.
    /// Keep a single continuous throat and grow it only through columns actually removed.
    fn offer_fine_bore(&mut self, tile: usize, mouth: Mouth, cap: &BoreCap) {
        use crate::land::BORE_GRID;
        let throat = cap.height(cap.roof);
        if !(cap.natural || cap.chipped) || self.floor.bed(tile) > throat + 1. / CELLS as f32 { return; }
        let over = self.floor.place;
        let under = mouth.place;
        let here = self.links().lie(over);
        let at = here.over(tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let old = self.links().holes.iter().position(|h| h.over == over && h.under == under && (h.x, h.y) == at);
        let before = old.and_then(|i| self.links().holes[i].cells());
        let mut rows = [0u16; BORE_GRID as usize];
        for [u, v, z] in self.floor.walls.bore_columns(tile) {
            if z as f32 / BORE_STEPS <= throat && cap.column_top(u, v).is_none() {
                rows[v as usize] |= 1 << u;
            }
        }
        let Some(rect) = cleared_rectangle(rows, before) else { return; };
        if before == Some(rect) { return; }
        if rect == [0, 0, BORE_GRID, BORE_GRID] {
            if self.bore_rock(tile, cap.sill()).is_ok() { self.finish_bore(tile, mouth, cap); }
            return;
        }
        let high = (cap.roof * CELLS as f32).floor() as i32 + self.links().lie(under).nought;
        let hole = Hole::fine(over, under, at, high, rect);
        if let Some(old) = old { self.sim.links.holes[old] = hole; }
        else { self.sim.links.holes.push(hole); }
        self.sim.links.bind_floor(&mut self.floor);
        self.floor.tall = true;
        self.floor.opened.push(tile);
        self.sim.dirty = true;
        self.place_within(under, |w| {
            let (x, y) = mouth.at;
            let tile = (y * w.floor.w + x) as usize;
            w.sim.links.bind_floor(&mut w.floor);
            w.floor.tall = true;
            w.floor.opened.push(tile);
            w.sim.dirty = true;
        });
    }

    /// Stage a new cut just above a generated slab with no rib under the strike.
    #[doc(hidden)]
    pub fn lab_laid_bore() -> Option<(Self, usize, (f32, f32))> { Self::lab_roof_bore(None) }

    /// The same over a generated timber or masonry bearer.
    #[doc(hidden)]
    pub fn lab_braced_bore(wood: bool) -> Option<(Self, usize, (f32, f32))> { Self::lab_roof_bore(Some(wood)) }

    fn lab_roof_bore(support: Option<bool>) -> Option<(Self, usize, (f32, f32))> {
        use crate::land::BORE_GRID;
        use gem_matter::{GRAIN, Stuff};
        let (mut w, tile, cap, (u, v)) = (0..8).find_map(|seed| {
            let mut w = World::new(seed, crate::Delver::ALL[0]).with_breaks();
            let reachable = w.floor.reachable(false);
            for (tile, reaches) in reachable.into_iter().enumerate() {
                if !reaches { continue; }
                let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
                if w.floor.shaft_lip(x, y).is_none() { continue; }
                let Some(mouth) = w.shaft_below(tile) else { continue; };
                let cap = w.bore_cap(mouth);
                if cap.top <= cap.roof || cap.top - cap.roof >= 0.18 || w.floor.bed(tile) < cap.sill() + 0.04 { continue; }
                let below = w.shaft_floor(mouth.place).unwrap();
                if below.beds.open(mouth.at.0, mouth.at.1) { continue; }
                let spans = below.laid(mouth.at.0, mouth.at.1, true).map(|p| p.beds(mouth.at.0, mouth.at.1)).unwrap_or_default();
                let at = (3..BORE_GRID - 3).flat_map(|u| (3..BORE_GRID - 3).map(move |v| (u, v))).find(|&(u, v)| {
                    let grid = BORE_GRID as f32;
                    let a = mouth.at.0 as f32 + u as f32 / grid;
                    let b = mouth.at.1 as f32 + v as f32 / grid;
                    let hits = |p: &&crate::pieces::Piece| p.from[0] < a + 1. / grid && p.to[0] > a
                        && p.from[1] < b + 1. / grid && p.to[1] > b;
                    if cap.column(u, v) != cap.sill() { return false; }
                    match support {
                        None => cap.pieces.iter().filter(hits).all(|p| p.from[2] >= mouth.roof && crate::crumbs::settles_as(p.of).is_some()),
                        Some(wood) => {
                            let point = [a + 0.5 / grid, b + 0.5 / grid, mouth.roof - GRAIN * 0.5];
                            let [u, v] = [point[0], point[1]].map(|m| (m / GRAIN).floor() as i32);
                            let supported = spans.iter().any(|p| matches!(p.cut, crate::paving::Cut::Along(_))
                                && p.holds(u, v) && (p.of == Stuff::Wood) == wood);
                            supported && cap.pieces.iter().filter(hits).all(|p| p.of == Stuff::Wood || crate::crumbs::settles_as(p.of).is_some())
                        }
                    }
                });
                if let Some(at) = at { return Some((w, tile, cap, at)); }
            }
            None
        })?;

        w.expose_bore(tile);
        let bed = ((cap.sill() + 0.02) * BORE_STEPS).ceil() / BORE_STEPS;
        w.floor.sink(tile, w.floor.bed(tile) - bed);
        let d = |u| (u as f32 + 0.5) / BORE_GRID as f32;
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        Some((w, tile, (x as f32 + d(u), y as f32 + d(v))))
    }

    #[doc(hidden)]
    pub fn lab_laid_bore_strike(&mut self, x: f32, y: f32) -> Option<&'static str> {
        let tile = self.floor.idx(x, y);
        if self.floor.yard_backing(tile) { self.yard_pick(tile, x, y, 0.20, 0.11) }
        else { self.bore_impact(tile, x, y, 0.20, 0.11) }
    }

    /// A working pit just above a laid roof that lies below country rock.
    #[doc(hidden)]
    pub fn lab_yard_bore() -> Option<(Self, usize, (f32, f32))> {
        use crate::land::{BORE_GRID, LAND, Soil};
        let (mut w, tile, mouth, (u, v)) = (LAND..LAND + 24).find_map(|seed| {
            let mut w = World::above(seed, crate::Delver::ALL[0]).with_breaks();
            w.below_wakes().then_some(())?;
            w.level_fits(2, |_, _, _| Some(()))?;
            let first = PlaceId::of(1, w.cycle);
            let second = PlaceId::of(2, w.cycle);
            let middle = w.shaft_floor(first)?;
            let lower = w.shaft_floor(second)?;
            let (a, b, c) = (w.lie_here()?, w.links().lie(first), w.links().lie(second));
            let (tile, mouth, cell) = (0..w.floor.tiles.len()).find_map(|tile| {
                let f = &w.floor;
                if !f.yard_paving(tile) || f.flags[tile] & SOLID != 0 || f.heaps.on(tile)
                    || f.deck_over(tile).is_some() || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == tile) { return None; }
                let o = a.over(tile as i32 % f.w, tile as i32 / f.w);
                if !matches!(shaft_column(middle, b, o, 1), Shaft::Rock) { return None; }
                let Shaft::Room(mouth) = shaft_column(lower, c, o, 2) else { return None; };
                let (x, y) = mouth.at;
                let i = (y * lower.w + x) as usize;
                if lower.roof_hole(i) || lower.beds.open(x, y) || lower.deck_over(i).is_some() { return None; }
                let cap = w.bore_cap(mouth);
                if cap.top <= cap.roof || cap.top - cap.roof >= 0.18 { return None; }
                let cell = (4..BORE_GRID - 4).flat_map(|u| (4..BORE_GRID - 4).map(move |v| (u, v))).find(|&(u, v)| {
                    if cap.column(u, v) != cap.sill() { return false; }
                    let grid = BORE_GRID as f32;
                    let a = x as f32 + u as f32 / grid;
                    let b = y as f32 + v as f32 / grid;
                    cap.pieces.iter().filter(|p| p.from[0] < a + 1. / grid && p.to[0] > a
                        && p.from[1] < b + 1. / grid && p.to[1] > b)
                        .all(|p| p.from[2] >= mouth.roof && crate::crumbs::settles_as(p.of).is_some())
                })?;
                Some((tile, mouth, cell))
            })?;
            Some((w, tile, mouth, cell))
        })?;

        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let cell = |i: i32| (i as f32 + 0.5) / BORE_GRID as f32;
        // Start after lifting the flags and most of the spoil from the working pit.
        let top = w.bore_cap(mouth).sill() + 0.02;
        w.floor.soil[tile] = Soil::Path;
        w.floor.sink(tile, w.floor.bed(tile) - top);
        w.floor.tall = true;
        w.rebuild();
        Some((w, tile, (x as f32 + cell(u), y as f32 + cell(v))))
    }

    /// The lab exposes a generated natural roof so one more local cut can reach it.
    #[doc(hidden)]
    pub fn lab_fine_bore() -> Option<(Self, usize)> {
        (0..8).find_map(|seed| {
            let mut w = Self::new(seed, crate::Delver::ALL[0]).with_breaks();
            let reachable = w.floor.reachable(false);
            let (tile, sill) = reachable.into_iter().enumerate().find_map(|(tile, reachable)| {
                let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
                if !reachable || w.floor.flags[tile] & SOLID != 0 || w.floor.shaft_lip(x, y).is_none() { return None; }
                let mouth = w.shaft_below(tile)?;
                let cap = w.bore_cap(mouth);
                (cap.natural && w.floor.bed(tile) > cap.sill() + 0.5).then_some((tile, cap.sill()))
            })?;
            w.expose_bore(tile);
            let bed = ((sill + 0.06) * BORE_STEPS).ceil() / BORE_STEPS;
            w.floor.sink(tile, w.floor.bed(tile) - bed);
            w.floor.tall = true;
            Some((w, tile))
        })
    }

    fn link_shaft(&mut self, tile: usize, mouth: Mouth, at: i32, drop_floor: bool, drop_roof: bool) {
        let (from, to) = (self.floor.place, mouth.place);
        let (a, b) = (self.links().lie(from), self.links().lie(to));
        let o = a.over(tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let high = at as f32 / CELLS as f32;
        self.sim.links.holes.retain(|h| !(h.partial() && h.over == from && (h.x, h.y) == o));
        self.sim.links.holes.push(Hole { over: from, under: to, x: o.0, y: o.1, w: 1, h: 1, at });
        let deep = self.floor_breaks(tile, high - a.nought as f32 / CELLS as f32 - WELL, drop_floor, drop_floor);
        self.place_within(to, |w| {
            w.roof_breaks(mouth.at, high - b.nought as f32 / CELLS as f32 + OPEN, drop_roof);
            w.sim.links.bind_floor(&mut w.floor);
        });
        self.brink_goes(tile, deep);
    }
    /// The upper mouth of a shaft, with whatever was still there going down.
    fn floor_breaks(&mut self, tile: usize, low: f32, paving: bool, rock: bool) -> f32 {
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let top = self.floor.ground[tile];
        // Moving goods measure their height from the ground, which is about to change.
        let in_air: Vec<_> = self.lost.iter().enumerate().filter(|(_, l)| {
            l.goods().is_some() && self.floor.idx(l.at.0, l.at.1) == tile
        }).map(|(i, l)| (i, self.floor.ground_at(l.at.0, l.at.1))).collect();
        let country = self.floor.is_country();
        let laid = (paving && !country).then(|| self.floor.paving_in_tile(x, y));
        if !self.floor.excavated(tile) { self.floor.walls.paving_forget(tile, false); }
        self.floor.walls.bore_keeps(tile, vec![]);
        self.floor.tall = true;
        self.floor.ground[tile] = low;
        self.floor.opened.push(tile);
        self.sim.dirty = true;
        if let Some(laid) = laid && (rock || !laid.is_empty()) {
            self.paving_falls(tile, top, &laid);
        }
        if country {
            // The soil above the bay already went into spoil. Keep the shaft's lip separate from the surrounding slopes.
            self.floor.soil[tile] = crate::land::Soil::Built;
        }
        self.sim.links.bind_floor(&mut self.floor);
        for (i, old) in in_air {
            let l = &mut self.lost[i];
            let drops = old - self.floor.ground_at(l.at.0, l.at.1);
            l.goes_by(V(0., 0., drops));
        }
        top - low
    }
    /// What stood or lay there goes along. Loose goods and lit bombs fall from where they lay, `deep` over the new ground.
    fn brink_goes(&mut self, tile: usize, deep: f32) {
        let (x, y) = (tile as i32 % self.floor.w, tile as i32 / self.floor.w);
        let (mx, my) = (x as f32 + 0.5, y as f32 + 0.5);
        for i in 0..self.floor.things.len() {
            let t = &self.floor.things[i];
            if t.gone || is_hung(t.kind) || self.floor.idx(t.x, t.y) != tile { continue; }
            let (kind, x, y, solid) = (t.kind, t.x, t.y, t.solid);
            if solid { if is_breakable(kind) { self.smash(i); } else { self.floor.things[i].gone = true; self.unblock(x, y); } continue; }
            // What is on its way already falls by itself.
            if self.goes(i) { continue; }
            if crate::tossing::armed_bomb(t) { self.floor.things[i].state = 1; }
            else if !crate::ground::portable(kind) { self.floor.things[i].gone = true; continue; }
            let lay = self.goods_lie(i).map_or(0., |(_, at, _)| at.2);
            // The collapsing surface tips loose goods into the opening.
            let v = V(mx - x, my - y, 0.) * 3.;
            self.goods_sent(i, deep + lay, v, V(1.3, 0.4, 0.9));
        }
        self.fires.retain(|f| (f.x, f.y) != (x, y));
    }
    /// And so it looks from below: stone comes down, and there is a shaft where it was.
    fn roof_breaks(&mut self, (x, y): (i32, i32), high: f32, slab: bool) {
        let tile = (y * self.floor.w + x) as usize;
        let (mx, my) = (x as f32 + 0.5, y as f32 + 0.5);
        self.floor.tall = true;
        // A piece counts its height from the ground it is over.
        if slab && !self.building.fallen.contains(&tile) { self.slab_falls(tile); }
        self.floor.walls.paving_forget(tile, true);
        self.bay_out(tile);
        self.floor.ceil[tile] = high;
        self.floor.opened.push(tile);
        self.sim.dirty = true;
        self.emit(Ev::RoofFall, mx, my, 1.);
        self.noise(mx, my, ROOF_HEARD, false);
    }
    /// For looking and testing: a real first floor, of the next run whose first floor has thin ground, two steps in front of that.
    pub fn lab_breaks(seed: u32) -> World {
        (seed..seed + 64).find_map(|s| {
            let mut w = World::new(s, crate::data::Delver::ALL[0]).with_breaks();
            let of: Vec<(f32, f32)> = w.floor.things.iter().filter(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y)).collect();
            let bare = |w: &World, x: f32, y: f32| { let i = w.floor.idx(x, y); !w.sim.walk[i] && !w.floor.things.iter().any(|t| !t.gone && w.floor.idx(t.x, t.y) == i) };
            let (x, y, d) = of.iter().flat_map(|t| [-1., 1.].map(|d| (t.0, t.1, d))).find(|(x, y, d)| (1..3).all(|k| bare(&w, x + d * k as f32, *y)))?;
            w.sets_down(x + d * 2., y);
            w.player.face = if d < 0. { 0. } else { std::f32::consts::PI };
            Some(w)
        }).expect("some first floor has thin ground")
    }
    /// The door that was not paid is owed below, as after any other way past it: told where one comes through, for the first time.
    pub(crate) fn owes_below(&mut self, toll: i32) {
        if self.toll > self.floor.toll { return; }
        let p = &mut self.player;
        p.owed = if self.sim.falls_free { 0 } else { toll.smaller(self.floor.free_gems + p.gems - self.floor.toll).max(0) };
        self.slate_follows();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_cut_and_later_excavation_count_spoil_once() {
        let mut w = World::new(0, crate::Delver::ALL[0]).with_breaks();
        let tile = w.lab_bore_site().expect("a paved tile above a deeper chamber");
        assert!(!w.lab_open_ground(tile) && w.floor.excavated(tile));
        let (x, y) = ((tile % w.floor.w as usize) as f32 + 0.34375, (tile / w.floor.w as usize) as f32 + 0.34375);
        let top = w.floor.bed(tile);
        let stock = |w: &World| Stuff::ALL.iter().filter(|&&of| gem_matter::bank::rests(of).is_some())
            .map(|&of| w.pools.owed(of) as f64).sum::<f64>();
        let before = stock(&w);
        assert_eq!(w.lab_bore_point(x, y, 0.17), None);
        let local = w.floor.bore_bed(x, y).expect("the point has cut the bed");
        assert!(local < top);
        assert_eq!(w.floor.bed(tile), top);
        assert_eq!(w.floor.bare_at(x + 0.0625, y), top);
        let at = [x, y, (local + top) * 0.5];
        assert!(w.floor.stands_at(at).is_none());
        let reach = crate::nav::flight(&w.floor, (at[0], at[1], at[2]), 0., 0., 0.2);
        assert!((reach - 0.03125).abs() < 1e-5, "the ray crosses the pocket and stops on its far wall: {reach}");
        let adjacent = w.floor.stands_at([x + 0.0625, y, at[2]]).unwrap().0;
        assert!(!adjacent.holds(at), "the neighboring rock ends at the edge of the cut");
        let crossing = w.floor.stands_in([x, y - 0.02, at[2]], [x + 0.07, y + 0.02, at[2] + 0.01], true);
        assert!(crossing.at(at).is_none() && crossing.at([x + 0.0625, y, at[2]]).is_some());
        assert!(w.floor.stands_in([x - 0.02, y - 0.02, at[2]], [x + 0.02, y + 0.02, at[2] + 0.01], true).pieces.is_empty());
        let fine_area = crate::scoops::BORE_AREA as f64;
        assert!((stock(&w) - before - fine_area * (top - local) as f64).abs() <= 1e-6);
        let mut saved = World::resume(&w.save_exact()).expect("the local cut saves");
        assert_eq!(saved.floor.bore_bed(x, y), Some(local));
        assert_eq!(stock(&saved), stock(&w));
        saved.bore_rock(tile, local).expect("the next cut can take the rest of the bed");
        assert_eq!(saved.floor.bore_bed(x, y), None);
        assert_eq!(saved.floor.bed(tile), local);
        let area = crate::tuning::wet::CELLS.pow(2) as f64 / crate::tuning::heaps::HIGH as f64;
        assert!((stock(&saved) - before - area * (top - local) as f64).abs() <= 1e-4);
    }

    #[test]
    fn a_stronger_pick_blow_cuts_a_wider_and_deeper_footprint() {
        let mut w = World::new(0, crate::Delver::ALL[0]).with_breaks();
        let tile = w.lab_bore_site().unwrap();
        assert!(!w.lab_open_ground(tile));
        let (x, y) = ((tile % w.floor.w as usize) as f32 + 0.53125, (tile / w.floor.w as usize) as f32 + 0.53125);
        let top = w.floor.bed(tile);
        w.lab_stand(x + 0.6, y);
        w.lab_pick();
        w.sim.pitch = -1.;
        let mut mild = w.clone();
        mild.sim.pitch = -0.15;
        let stock = |w: &World| Stuff::ALL.iter().filter(|&&of| gem_matter::bank::rests(of).is_some())
            .map(|&of| w.pools.owed(of) as f64).sum::<f64>();
        let before = stock(&w);
        assert!(mild.floor_hewn(x, y, 1));
        assert!(w.floor_hewn(x, y, 8));
        let mild_cut = mild.floor.bore_bed(x, y).unwrap();
        let center = w.floor.bore_bed(x, y).unwrap();
        let edge = w.floor.bore_bed(x + 0.125, y).unwrap();
        assert!(center < mild_cut && center < edge && edge < top, "center {center}, mild {mild_cut}, edge {edge}, ground {top}");
        assert_eq!(w.floor.bore_bed(x + 0.4375, y), None);
        let columns = w.floor.walls.bore_pockets(tile);
        assert!(columns.len() > mild.floor.walls.bore_pockets(tile).len());
        let volume: f64 = columns.iter().map(|p| (top - p[2] as f32 / BORE_STEPS) as f64).sum();
        assert!((stock(&w) - before - volume * crate::scoops::BORE_AREA as f64).abs() <= 1e-6);
        let z = (edge + center) * 0.5;
        let saved = World::resume(&w.save_exact()).unwrap();
        assert!(saved.floor.stands_at([x, y, z]).is_none());
        assert!(saved.floor.stands_at([x + 0.125, y, z]).is_some());
        assert_eq!(saved.floor.walls.bore_pockets(tile), columns);
    }

    #[test]
    fn a_maul_crushes_a_local_patch_of_exposed_shaft_rock() {
        let mut w = World::new(0, crate::Delver::ALL[0]).with_breaks();
        let tile = w.lab_bore_site().unwrap();
        assert!(!w.lab_open_ground(tile));
        let (x, y) = ((tile % w.floor.w as usize) as f32 + 0.53125, (tile / w.floor.w as usize) as f32 + 0.53125);
        let top = w.floor.bed(tile);
        w.lab_stand(x + 0.6, y);
        w.player.weapons.push(crate::Weapon::Maul);
        w.equip(crate::Weapon::Maul);
        w.sim.pitch = -1.;
        assert_eq!(w.digs(), 0.);
        assert!(w.floor_hewn(x, y, 4));
        assert_eq!(w.floor.bed(tile), top, "the whole tile stays up");
        assert!(w.floor.walls.bore_pockets(tile).len() > 1);
    }

    #[test]
    fn a_pick_footprint_continues_across_two_exposed_rock_tiles() {
        let mut w = World::new(0, crate::Delver::ALL[0]).with_breaks();
        let (first, second) = (0..w.floor.tiles.len()).find_map(|i| {
            let at = (i as i32 % w.floor.w, i as i32 / w.floor.w);
            let j = i + 1;
            if w.floor.shaft_lip(at.0, at.1).is_none() || w.floor.shaft_lip(at.0 + 1, at.1).is_none()
                || w.floor.flags[i] & SOLID != 0 || w.floor.flags[j] & SOLID != 0
                || (w.floor.bed(i) - w.floor.bed(j)).abs() > 0.05 { return None; }
            (w.has_deep_shaft_target(i) && w.has_deep_shaft_target(j)).then_some((i, j))
        }).expect("two adjacent generated flagstones with a deep destination");
        assert!(!w.lab_open_ground(first) && !w.lab_open_ground(second));
        assert!(w.floor.excavated(first) && w.floor.excavated(second));
        let edge = (second % w.floor.w as usize) as f32;
        let y = (second / w.floor.w as usize) as f32 + 0.53125;
        assert_eq!(w.bore_impact(first, edge - 0.03125, y, 0.12, 0.24), None);
        assert!(w.floor.bore_bed(edge - 0.03125, y).is_some());
        assert!(w.floor.bore_bed(edge + 0.03125, y).is_some());
        assert_eq!(w.floor.bore_bed(edge + 0.4, y), None);
    }

    #[test]
    fn a_fine_breakthrough_keeps_both_rims_and_grows_with_the_cut() {
        let (mut w, tile) = World::lab_fine_bore().expect("a generated natural roof reachable from above");
        let (a, b) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let (x, y) = (a as f32 + 0.53125, b as f32 + 0.53125);
        let room = w.shaft_below(tile).unwrap();
        let top = w.floor.bed(tile);
        assert!(w.floor.shaft_port(tile, false).is_none());
        assert_eq!(w.lab_bore_point(x, y, 0.15), None);
        let from = w.floor.place;
        let port = w.floor.shaft_port(tile, false).expect("the cleaved column opens into the real room");
        assert!(port.contains(x, y) && !port.contains(x + 0.0625, y));
        assert_eq!(w.floor.bare_at(x, y), port.surface);
        assert_eq!(w.floor.bare_at(x + 0.0625, y), top);
        assert_eq!(w.floor.bears(x, y, top), top, "the rim still bears someone wider than the opening");
        let views = w.sights();
        let [view] = views.as_slice() else { panic!("one partial shaft in the generated floor"); };
        assert_eq!(view.to, room.place);
        assert_eq!(view.open[0].0[2..], [0.0625, 0.0625]);
        let sight = view.open[0].1;
        let clear = |w: &World| {
            assert!(w.floor.stands_at([x, y, sight + 0.02]).is_none());
            assert!(w.floor.stands_at([x + 0.0625, y, sight + 0.02]).is_some());
        };
        clear(&w);
        let mut saved = World::resume(&w.save_exact()).expect("both mouths of the fine shaft survive exact reload");
        clear(&saved);
        let under = (room.at.0 as f32 + 0.53125, room.at.1 as f32 + 0.53125);
        saved.place_within(room.place, |w| {
            let tile = w.floor.idx(under.0, under.1);
            let port = w.floor.shaft_port(tile, true).expect("the natural ceiling has the other mouth");
            assert!(port.contains(under.0, under.1));
            let h = w.floor.ceil[tile] + 0.02;
            assert!(w.floor.stands_at([under.0, under.1, h]).is_none());
            assert!(w.floor.stands_at([under.0 + 0.0625, under.1, h]).is_some());
            let box_cut = w.floor.stands_in([under.0 - 0.02, under.1 - 0.02, h],
                [under.0 + 0.09, under.1 + 0.02, h + 0.02], true);
            assert!(box_cut.at([under.0, under.1, h]).is_none());
            assert!(box_cut.at([under.0 + 0.0625, under.1, h]).is_some());
        }).expect("the lower floor is awake");

        assert_eq!(saved.lab_bore_point(x + 0.0625, y, 0.15), None);
        let port = saved.floor.shaft_port(tile, false).unwrap();
        assert!(port.contains(x, y) && port.contains(x + 0.0625, y) && !port.contains(x + 0.125, y));
        assert_eq!(saved.links().holes.len(), 1);
        assert!(saved.lab_open_ground(tile));
        assert!(saved.floor.floor_hole(tile));
        assert!(saved.floor.shaft_port(tile, false).is_none());
        assert!(saved.links().holes[0].over == from && !saved.links().holes[0].partial());
        assert_eq!(saved.links().holes.len(), 1);
    }

    #[test]
    fn opening_the_ground_under_a_lit_bomb_sends_it_down_with_its_fuse() {
        let (mut w, tile) = World::lab_fine_bore().expect("a generated natural roof reachable from above");
        let (x, y) = ((tile % w.floor.w as usize) as f32, (tile / w.floor.w as usize) as f32);
        let from = w.floor.place;
        let to = w.shaft_below(tile).unwrap().place;
        assert_eq!(w.lab_bore_point(x + 0.53125, y + 0.53125, 0.15), None);
        let port = w.floor.shaft_port(tile, false).unwrap();
        let (bx, by) = (x + 0.40625, y + 0.40625);
        assert!(!port.contains(bx, by), "the planted bomb starts on solid rock");
        let fuse = crate::tuning::BOMB_FUSE;
        let t = w.floor.add_thing(ThingKind::Bomb, bx, by, 0);
        (t.on, t.t) = (true, fuse);
        let bomb = t.id;
        assert!(!w.goes(bomb));
        assert!(w.lab_open_ground(tile) && w.floor.floor_hole(tile));
        assert!(!w.floor.things[bomb].gone && w.goes(bomb), "the supported bomb becomes a falling body");
        assert_eq!(w.floor.things[bomb].t, fuse);
        let mut w = World::resume(&w.save_exact()).expect("the opened floor and the bomb in flight can be saved");
        assert!(w.goes(bomb) && w.floor.things[bomb].t == fuse);

        let mut left = None;
        let mut booms = 0;
        for _ in 0..210 {
            w.step(&Input::default());
            assert_eq!(w.floor.place, from);
            left = left.or_else(|| w.place_within(to, |w| {
                w.floor.things.iter().find(|t| crate::tossing::armed_bomb(t)).map(|t| t.t)
            }).flatten());
            assert!(w.events.iter().all(|e| e.kind != Ev::Boom), "the bomb does not detonate upstairs");
            booms += w.links().beyond.iter().filter(|(id, e)| *id == to && e.kind == Ev::Boom).count();
        }
        let left = left.expect("the same lit bomb reaches the generated room below");
        assert!(0. < left && left < fuse);
        assert_eq!(booms, 1, "the bomb detonates once below");
    }

    #[test]
    fn opening_the_ground_keeps_a_rolling_bomb_at_its_world_height() {
        let (mut w, tile) = World::lab_fine_bore().expect("a generated natural roof reachable from above");
        let (x, y) = ((tile % w.floor.w as usize) as f32 + 0.53125, (tile / w.floor.w as usize) as f32 + 0.53125);
        let mouth = w.shaft_below(tile).unwrap();
        let top = w.floor.ground_at(x, y);
        let id = w.set_down(ThingKind::Bomb, x, y, 0);
        (w.floor.things[id].on, w.floor.things[id].t) = (true, crate::tuning::BOMB_FUSE);
        w.goods_sent(id, 0.6, V(0.5, 0., 0.), V(0., 1., 0.));
        let body = w.lost.iter().find(|l| l.goods() == Some(id)).unwrap();
        let (at, v, spin) = (body.at + V(0., 0., top), body.v, body.spin);

        let cap = w.bore_cap(mouth);
        let plane = (cap.top * CELLS as f32).floor() as i32 + w.links().lie(mouth.place).nought;
        w.link_shaft(tile, mouth, plane, false, false);
        assert!(w.floor.ground_at(x, y) < top);
        let body = w.lost.iter().find(|l| l.goods() == Some(id)).unwrap();
        assert!((body.at + V(0., 0., w.floor.ground_at(x, y)) - at).len() < 1e-5);
        assert_eq!((body.v, body.spin), (v, spin));
    }

    #[test]
    fn separate_cuts_stop_at_the_surviving_roof_pieces_beneath_them() {
        use crate::land::BORE_GRID;
        let (mut w, tile, mouth, cap, thick, thin) = (0..8).find_map(|seed| {
            let mut w = World::new(seed, crate::Delver::ALL[0]).with_breaks();
            let reachable = w.floor.reachable(false);
            let (tile, mouth, cap, thick, thin) = reachable.into_iter().enumerate().find_map(|(tile, reachable)| {
                let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
                if !reachable || w.floor.flags[tile] & SOLID != 0 || w.floor.wild(x, y)
                    || w.floor.shaft_lip(x, y).is_none() { return None; }
                let mouth = w.shaft_below(tile)?;
                if mouth.place == PlaceId::of(2, w.cycle) { return None; }
                let cap = w.bore_cap(mouth);
                if cap.pieces.is_empty() || w.floor.bed(tile) < cap.sill() + 0.15 { return None; }
                let cells = || (0..BORE_GRID).flat_map(|v| (0..BORE_GRID).map(move |u| (u, v)));
                let thick = cells().find(|&(u, v)| cap.column(u, v) == cap.sill())?;
                let thin = cells().find(|&(u, v)| cap.column(u, v) <= cap.sill() - 0.06
                    && (u - thick.0).abs() + (v - thick.1).abs() >= 2)?;
                Some((tile, mouth, cap, thick, thin))
            })?;
            Some((w, tile, mouth, cap, thick, thin))
        }).expect("a generated deep bore over a roof with pieces of different heights");

        w.expose_bore(tile);
        let sill = cap.sill();
        let top = ((sill + 0.03) * BORE_STEPS).ceil() / BORE_STEPS;
        // Start just above the roof to isolate the last blow from all the spoil of drilling down.
        w.floor.sink(tile, w.floor.bed(tile) - top);
        let (x, y) = ((tile % w.floor.w as usize) as f32, (tile / w.floor.w as usize) as f32);
        let point = |(u, v): (i32, i32)| (x + (u as f32 + 0.5) / BORE_GRID as f32, y + (v as f32 + 0.5) / BORE_GRID as f32);
        let tall = point(thick);
        let short = point(thin);
        let before_roof = w.shaft_floor(mouth.place).unwrap().roof_pieces(mouth.at.0, mouth.at.1);
        assert_eq!(w.lab_bore_point(tall.0, tall.1, 0.23), None);
        assert_eq!(w.lab_bore_point(short.0, short.1, 0.23), None);
        let low = cap.column(thin.0, thin.1).larger(top - 0.23);
        let low = (low * BORE_STEPS).ceil() / BORE_STEPS;
        assert!(low < sill);

        for world in [&w, &World::resume(&w.save_exact()).unwrap()] {
            assert_eq!(world.floor.bore_bed(tall.0, tall.1), Some(sill));
            assert_eq!(world.floor.bore_bed(short.0, short.1), Some(low));
            let z = (sill + low) * 0.5;
            assert!(world.floor.stands_at([tall.0, tall.1, z]).is_some());
            assert!(world.floor.stands_at([short.0, short.1, z]).is_none());
            assert!(world.links().holes.is_empty());
            assert_eq!(world.shaft_floor(mouth.place).unwrap().roof_pieces(mouth.at.0, mouth.at.1), before_roof);
        }
    }

    #[test]
    fn a_pick_takes_roof_grains_from_above_and_opens_only_the_cleared_mouth() {
        use gem_matter::GRAIN;
        let (mut w, tile, (x, y)) = World::lab_laid_bore().expect("a reachable generated slab");
        let mouth = w.shaft_below(tile).unwrap();
        let (a, b) = mouth.at;
        let (px, py) = (a as f32 + x.fract(), b as f32 + y.fract());
        let volume = |w: &World| {
            w.shaft_floor(mouth.place).unwrap().roof_grains(a, b).unwrap().into_iter().flatten().count()
        };
        let before = volume(&w);
        assert!(before > 0);
        assert_eq!(w.lab_laid_bore_strike(x, y), None);
        assert_eq!(volume(&w), before, "the first strike still meets the rock above the cap");

        for _ in 0..12 {
            w.lab_laid_bore_strike(x, y);
            if w.floor.shaft_port(tile, false).is_some() { break; }
        }
        let port = w.floor.shaft_port(tile, false).expect("a tool-width cut breaches the laid cap");
        assert!(port.contains(x, y));
        assert!(port.bounds[2] - port.bounds[0] < 1.);
        let remaining = volume(&w);
        assert!(remaining > 0 && remaining < before);

        let saved = World::resume(&w.save_exact()).unwrap();
        assert_eq!(volume(&saved), remaining, "collapse still owns exactly the uncut roof grains");
        let below = saved.shaft_floor(mouth.place).unwrap();
        let tile = (b * below.w + a) as usize;
        assert!(below.shaft_port(tile, true).unwrap().contains(px, py));
        assert!(below.stands_at([px, py, mouth.roof + GRAIN * 0.5]).is_none());
        let surviving = below.roof_pieces(a, b).into_iter().find(|p| p.from[2] >= mouth.roof).unwrap();
        let sample = std::array::from_fn(|k| (surviving.from[k] + surviving.to[k]) * 0.5);
        assert!(below.stands_at(sample).is_some());
    }

    #[test]
    fn a_shaft_cuts_timber_and_masonry_bearers_at_the_strike() {
        use crate::paving::TILE;
        use gem_matter::GRAIN;
        for wood in [false, true] {
            let (mut w, tile, (x, y)) = World::lab_braced_bore(wood).expect("a reachable roof bearer");
            let mouth = w.shaft_below(tile).unwrap();
            let (a, b) = mouth.at;
            let at = [a as f32 + x.fract(), b as f32 + y.fract(), mouth.roof - GRAIN * 0.5];
            let volume = |world: &World| {
                let below = world.shaft_floor(mouth.place).unwrap();
                let (low, grains) = below.laid_roof_grains(a, b, true).unwrap();
                grains.iter().take((-low * TILE * TILE) as usize).flatten().count()
            };
            let before = volume(&w);
            assert!(before > 0);
            assert!(w.shaft_floor(mouth.place).unwrap().stands_at(at).is_some());
            for _ in 0..28 {
                w.lab_laid_bore_strike(x, y);
                if w.floor.shaft_port(tile, false).is_some_and(|port| port.contains(x, y)) { break; }
            }
            assert!(w.floor.shaft_port(tile, false).is_some_and(|port| port.contains(x, y)), "wood={wood}");
            let left = volume(&w);
            assert!(left > 0 && left < before);
            let mut restored = World::resume(&w.save_exact()).unwrap();
            assert!(restored.place_within(mouth.place, |w| w.building.beams.iter().any(|b| b.spars.iter().any(|s| s.left < 1.))).unwrap(),
                "the cut cross-section reduces the span's load capacity after reload");
            let below = restored.shaft_floor(mouth.place).unwrap();
            let i = (b * below.w + a) as usize;
            assert_eq!(volume(&restored), left);
            assert!(below.walls.roof_top_cut(i).iter().any(|p| p[2] < 0));
            assert!(below.shaft_port(i, true).is_some_and(|port| port.contains(at[0], at[1])));
            assert!(below.stands_at(at).is_none());
            let spar = below.roof_pieces(a, b).into_iter().find(|p| p.from[2] < mouth.roof).unwrap();
            let beside = std::array::from_fn(|k| (spar.from[k] + spar.to[k]) * 0.5);
            assert!(below.stands_at(beside).is_some());
        }
    }

    #[test]
    fn residual_blast_pressure_opens_a_local_cut_through_a_generated_cap() {
        let (before, tile, (x, y)) = World::lab_laid_bore().expect("a reachable generated slab");
        let mut w = before.clone();
        let mouth = w.shaft_below(tile).unwrap();
        let (a, b) = mouth.at;
        let roof_grains = |w: &World| {
            w.shaft_floor(mouth.place).unwrap().roof_grains(a, b).unwrap().into_iter().flatten().count()
        };
        let original = roof_grains(&w);
        let blast = |world: &mut World, reach| {
            let push = world.shove(x, y, reach);
            world.blast_terrain(&push, world.floor.bare_at(x, y) + 0.02, Default::default());
        };
        let mut glancing = before;
        let bed = glancing.floor.bare_at(x, y);
        blast(&mut glancing, 0.023);
        assert!(glancing.floor.bare_at(x, y) < bed, "the weaker blast still cuts the backing");
        assert!(glancing.floor.shaft_port(tile, false).is_none());
        assert_eq!(roof_grains(&glancing), original, "pressure spent above the cap cannot remove its grains");

        blast(&mut w, 0.24);
        let port = w.floor.shaft_port(tile, false).expect("pressure left at the cap can open a narrow throat");
        assert!(port.contains(x, y));
        assert!(port.bounds[2] - port.bounds[0] < 0.5);
        let remaining = roof_grains(&w);
        assert!(0 < remaining && remaining < original);
        let saved = World::resume(&w.save_exact()).unwrap();
        assert_eq!(roof_grains(&saved), remaining);
        assert_eq!(saved.links().holes, w.links().holes);
        let below = saved.shaft_floor(mouth.place).unwrap();
        let (x, y) = (a as f32 + x.fract(), b as f32 + y.fract());
        assert!(below.stands_at([x, y, mouth.roof + gem_matter::GRAIN * 0.5]).is_none());
        assert!(below.roof_pieces(a, b).iter().any(|p| p.from[2] >= mouth.roof));
    }

    #[test]
    fn a_downward_shaft_enters_the_grain_it_shot_out_of_a_generated_cap() {
        use crate::arsenal::Shaft;
        use gem_matter::{Figure, GRAIN, V};
        for (mut w, tile, (x, y)) in [World::lab_yard_bore().unwrap(), World::lab_laid_bore().unwrap()] {
            let mouth = w.shaft_below(tile).unwrap();
            let start = w.floor.bed(tile) + GRAIN;
            let way = (0., 0., -0.5);
            assert!(crate::nav::shot_in(&w, (x, y, start), way, 1.).roof.is_none());
            w.lab_laid_bore_strike(x, y);
            let roof = w.exposed_bore_roof(tile).expect("the backing has reached the roof");
            assert!(roof.exposes(x, y));
            let exact = roof.shot([x, y, start], [way.0, way.1, way.2], (0., 1.)).expect("an occupied roof grain on the line");
            let ray = crate::nav::shot_in(&w, (x, y, start), way, 1.);
            let hit = ray.roof.unwrap_or_else(|| panic!("depth {} trace {}, first {}, start {start}, bed {}", w.depth, exact.along, ray.line(), w.floor.bed(tile)));
            assert_eq!(hit.bore, Some((mouth.place, tile)));
            let source = w.floor.place;
            let depth = start + hit.along * way.2;
            let fire = |w: &mut World| {
                w.player.arms.shot.push(Shaft { at: V(x, y, start), v: V(0., 0., (depth - GRAIN * 0.5 - start) / crate::tuning::DT),
                    head: 0, left: 3., damage: 2, rune: None });
                w.shafts_step();
            };
            let debris = |w: &World| {
                let below = w.links().awake.iter().find(|f| f.floor.place == mouth.place).unwrap();
                below.grains.iter().filter(|g| g.stuff == hit.of && g.stays()).count()
            };
            let had = debris(&w);
            fire(&mut w);
            assert_eq!(w.floor.place, source);
            assert!(w.shafts().is_empty());
            assert_eq!(w.lost.iter().filter(|l| l.figure == Figure::Arrow).count(), 1);
            assert_eq!(w.shaft_floor(mouth.place).unwrap().walls.roof_grain_cut(hit.tile), &[hit.grain]);
            assert_eq!(debris(&w), had + 1);
            let mut w = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{}", w.save_why_not()));
            fire(&mut w);
            assert_eq!(w.shafts().len(), 1, "the second arrow enters the saved cut");
            assert!(w.shafts()[0].at.2 < depth);
            assert_eq!(w.shaft_floor(mouth.place).unwrap().walls.roof_grain_cut(hit.tile), &[hit.grain]);
        }
    }

    #[test]
    fn a_live_powder_shot_chips_the_dungeon_masonry_below_the_courtyard() {
        let (mut w, tile, (x, y)) = World::lab_yard_bore().unwrap();
        let mouth = w.shaft_below(tile).unwrap();
        w.lab_laid_bore_strike(x, y);
        let roof = w.exposed_bore_roof(tile).unwrap();
        let z = roof.pieces.iter().filter(|p| p.from[0] <= x && x < p.to[0] && p.from[1] <= y && y < p.to[1])
            .map(|p| p.to[2]).reduce(Alike::larger).unwrap();
        let stand = x.floor() + 0.85;
        w.sets_down(stand, y);
        w.mobs.clear();
        w.phase = Phase::Play;
        w.player.safe_until = f32::MAX;
        w.player.weapon = crate::Weapon::Pistol;
        w.player.charges = 1;
        w.player.ready_at = 0.;
        let pitch = (z - (w.player.z + w.player.eyes() - 0.1)).arctangent2(stand - x);
        let aim = Some(std::f32::consts::PI);
        for _ in 0..30 {
            w.step(&Input { aim, pitch, attack: true, ..Default::default() });
            if w.player.charges == 0 { break; }
        }
        assert_eq!(w.player.charges, 0);
        let w = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{}", w.save_why_not()));
        assert_eq!(w.shaft_floor(mouth.place).unwrap().walls.roof_grain_cut(roof.lower_tile).len(), 1);
        assert!(w.floor.shaft_port(tile, false).is_none());
    }

    #[test]
    fn courtyard_blast_pressure_spends_itself_on_the_rock_and_roof_it_reaches() {
        let (before, tile, (x, y)) = World::lab_yard_bore().expect("a courtyard pit above a laid roof");
        let mut w = before.clone();
        let mouth = w.shaft_below(tile).unwrap();
        let (a, b) = mouth.at;
        let grains = |w: &World| {
            w.shaft_floor(mouth.place).unwrap().roof_grains(a, b).unwrap().into_iter().flatten().count()
        };
        let original = grains(&w);
        let blast = |world: &mut World, reach| {
            let push = world.shove(x, y, reach);
            world.blast_terrain(&push, world.floor.bare_at(x, y) + 0.02, Default::default());
        };
        let mut glancing = before;
        let bed = glancing.floor.bare_at(x, y);
        assert!(!glancing.floor.excavated(tile));
        blast(&mut glancing, 0.023);
        assert!(glancing.floor.bare_at(x, y) < bed, "a glancing blast still chips the backing");
        assert_eq!(grains(&glancing), original);
        assert!(glancing.floor.shaft_port(tile, false).is_none());
        assert_eq!(glancing.floor.bed(tile), bed, "unreached columns keep the level bed in place");

        blast(&mut w, 0.24);
        let upper = w.floor.shaft_port(tile, false).expect("pressure left at the cap opens part of it");
        assert!(upper.contains(x, y) && upper.bounds[2] - upper.bounds[0] < 0.5);
        assert!(!w.floor.floor_hole(tile));
        let remaining = grains(&w);
        assert!(0 < remaining && remaining < original);
        let saved = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{}", w.save_why_not()));
        assert_eq!(grains(&saved), remaining);
        assert_eq!(saved.links().holes, w.links().holes);
        let lower = saved.shaft_floor(mouth.place).unwrap();
        let lower_port = lower.shaft_port((b * lower.w + a) as usize, true).unwrap();
        let (x, y) = (a as f32 + x.fract(), b as f32 + y.fract());
        assert!(lower_port.contains(x, y) && lower.stands_at([x, y, mouth.roof + gem_matter::GRAIN * 0.5]).is_none());
        assert!(lower.roof_pieces(a, b).iter().any(|p| p.from[2] >= mouth.roof));
    }

    #[test]
    fn an_offscreen_courtyard_bomb_opens_a_saved_shaft() {
        let (mut w, tile, (x, y)) = World::lab_yard_bore().expect("a courtyard pit above a laid roof");
        let source = w.floor.place;
        let mouth = w.shaft_below(tile).unwrap();
        let (a, b) = mouth.at;
        let cap = w.bore_cap(mouth);
        // Leave backing above the cap so the bomb has to excavate the courtyard first.
        let bed = cap.sill() + 0.18;
        w.floor.sink(tile, w.floor.bed(tile) - bed);
        w.lab_bomb(x, y);
        w.floor.things.last_mut().unwrap().t = crate::tuning::DT * 0.5;
        w.lab_under();
        let player = w.floor.place;
        let entry = w.links().holes.iter().find(|h| h.over == source && h.under == player).unwrap();
        let (px, py) = w.links().lie(player).under(entry.x, entry.y);
        w.sets_down(px as f32 + 0.5, py as f32 + 0.5);
        w.phase = Phase::Play;
        w.player.safe_until = f32::MAX;
        let mut w = World::resume(&w.save_exact()).expect("the lit bomb survives a save while the player is below");
        let at = w.links().lie(source).over(x.floor() as i32, y.floor() as i32);
        let connected = |w: &World| w.links().holes.iter().any(|h| h.over == source && h.under == mouth.place && (h.x, h.y) == at)
            && w.links().hole_at(source, x, y);
        assert!(!connected(&w));
        assert!(w.shaft_floor(mouth.place).unwrap().roof_grains(a, b).unwrap().into_iter().any(|g| g.is_some()));
        for _ in 0..60 {
            w.step(&Input::default());
            if connected(&w) { break; }
        }
        let upper = w.shaft_floor(source).expect("the courtyard stays awake");
        assert_eq!(w.floor.place, player);
        assert!(upper.things.iter().any(|t| t.kind == ThingKind::Bomb && t.x == x && t.y == y && t.gone));
        assert!(connected(&w), "blast left bed at {} and links {:?}", upper.bed(tile), w.links().holes);
        assert!(w.sim.bore_cuts.is_empty());
        let saved = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("{}", w.save_why_not()));
        assert_eq!(saved.floor.place, player);
        assert_eq!(saved.links().holes, w.links().holes);
        assert!(connected(&saved));
        let upper = saved.shaft_floor(source).unwrap();
        assert!(upper.floor_hole(tile) || upper.shaft_port(tile, false).is_some_and(|p| p.contains(x, y)));
        let lower = saved.shaft_floor(mouth.place).unwrap();
        let roof = (b * lower.w + a) as usize;
        assert!(lower.roof_hole(roof)
            || lower.shaft_port(roof, true).is_some_and(|p| p.contains(a as f32 + x.fract(), b as f32 + y.fract())));
    }

    #[test]
    fn an_offscreen_bomb_chips_a_laid_cap_on_the_floor_below_it() {
        let (mut w, tile, (x, y)) = World::lab_laid_bore().expect("a reachable generated slab");
        let source = w.floor.place;
        let mouth = w.shaft_below(tile).unwrap();
        let (a, b) = mouth.at;
        let top_edits = |w: &World| -> usize {
            let floor = w.shaft_floor(mouth.place).unwrap();
            let tile = (b * floor.w + a) as usize;
            floor.walls.roof_top_cut(tile).len()
        };
        w.lab_bomb(x, y);
        w.floor.things.last_mut().unwrap().t = crate::tuning::DT * 0.5;
        let stair = w.floor.things.iter().position(|t| t.kind == ThingKind::Stairs).unwrap();
        assert!(w.stair_shaft(stair));
        assert!(w.walks_over(2));
        let player = w.floor.place;
        w.phase = Phase::Play;
        w.player.safe_until = f32::MAX;
        let mut w = World::resume(&w.save_exact()).expect("the lit bomb survives a save");
        assert_eq!(top_edits(&w), 0);
        for _ in 0..60 {
            w.step(&Input::default());
            if top_edits(&w) > 0 { break; }
        }
        let floor = w.shaft_floor(source).expect("the source floor stays awake");
        assert!(floor.things.iter().any(|t| t.kind == ThingKind::Bomb && t.x == x && t.y == y && t.gone));
        assert_eq!(w.floor.place, player);
        assert!(w.sim.bore_cuts.is_empty());
        let edited = top_edits(&w);
        assert!(edited > 0, "upper-floor pressure reaches the actual cap after the remote fuse fires");
        let saved = World::resume(&w.save_exact()).expect("the remote cap edit survives reload");
        assert_eq!(top_edits(&saved), edited);
        assert_eq!(w.links().holes, saved.links().holes);
    }

    #[test]
    fn the_world_survey_reads_the_cut_under_its_sample() {
        let mut w = World::new(0, crate::Delver::ALL[0]).with_breaks();
        let tile = w.lab_bore_site().unwrap();
        assert!(!w.lab_open_ground(tile));
        let (a, b) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let (x, y) = (a as f32 + 0.625, b as f32 + 0.625);
        assert_eq!(w.lab_bore_point(x, y, 0.24), None);
        let bed = w.floor.bore_bed(x, y).unwrap();
        let land = Floor::land(w.sky.seed);
        let mut world = Whole::new(w.seed, &land);
        let lie = w.lie_here().unwrap();
        world.puts(lie, &w.floor);
        let (u, v) = lie.over(a, b);
        let z = lie.nought + crate::lie::cell(bed);
        assert_eq!(world.stands(u * CELLS + 2, v * CELLS + 2, z), crate::lie::Stands::Air(w.floor.place));
        assert_ne!(world.stands(u * CELLS + 1, v * CELLS + 2, z), crate::lie::Stands::Air(w.floor.place));
    }

    #[test]
    fn old_bore_pockets_keep_their_area_when_a_fine_cut_crosses_them() {
        let mut w = World::new(0, crate::Delver::ALL[0]).with_breaks();
        let tile = w.lab_bore_site().unwrap();
        assert!(!w.lab_open_ground(tile));
        let (x, y) = ((tile % w.floor.w as usize) as f32, (tile / w.floor.w as usize) as f32);
        let top = w.floor.bed(tile);
        let old = (top * BORE_STEPS).floor() as i32 - 40;
        w.floor.walls.bore_keeps(tile, vec![[1, 1, old]]);
        let mut w = World::resume(&w.save_exact()).expect("legacy quarter-tile records still load");
        let [a, b] = [x + 0.34375, y + 0.34375];
        assert_eq!(w.lab_bore_point(a, b, 0.04), None);
        let old = old as f32 / BORE_STEPS;
        assert!(w.floor.bore_bed(a, b).is_some_and(|z| z < old));
        let w = World::resume(&w.save_exact()).expect("the upgraded records load");
        assert_eq!(w.floor.bore_bed(a + 0.0625, b), Some(old));
        assert_eq!(w.floor.bore_bed(x + 0.5, b), None);
    }

    #[test]
    fn a_shaft_reaches_a_room_two_levels_down_through_country_rock() {
        let (seed, source, landing) = (0..12).find_map(|seed| {
            let mut w = World::new(seed, crate::Delver::ALL[0]).with_breaks();
            w.below_wakes().then_some(())?;
            w.level_fits(3, |_, _, _| Some(()))?;
            let middle = PlaceId::of(2, w.cycle);
            let to = PlaceId::of(3, w.cycle);
            let (a, b, c) = (w.lie_here()?, w.links().lie(middle), w.links().lie(to));
            let upper = &w.floor;
            let skipped = w.shaft_floor(middle)?;
            let lower = w.shaft_floor(to)?;
            let reachable = upper.reachable(false);
            let (source, landing) = (0..upper.tiles.len()).find_map(|i| {
                let (x, y) = (i as i32 % upper.w, i as i32 / upper.w);
                if y < 1 || !reachable[i] || upper.flags[i] & SOLID != 0 || upper.heaps.on(i) || upper.shaft_lip(x, y).is_none()
                    || upper.feet(i - upper.w as usize, i) != crate::heights::Go::Walk { return None; }
                let o = a.over(x, y);
                let (mx, my) = b.under(o.0, o.1);
                if skipped.inside(mx, my) {
                    let j = (my * skipped.w + mx) as usize;
                    if skipped.tiles[j] != Tile::Void || skipped.built_in(mx, my).is_some() || skipped.shaft_lined(j) { return None; }
                }
                let q = c.under(o.0, o.1);
                if !lower.inside(q.0, q.1) { return None; }
                let j = (q.1 * lower.w + q.0) as usize;
                let gap = upper.ground[i] - lower.ceil[j] + (a.nought - c.nought) as f32 / CELLS as f32;
                if !lower.shaft_landing(j) || gap <= 2. * WHOLE { return None; }
                let spare: f32 = upper.beside(i)
                    .filter(|&j| upper.tiles[j] == Tile::Floor && upper.flags[j] & SOLID == 0 && upper.door_at[j] < 0)
                    .flat_map(|j| w.pools.tile(j as i32 % upper.w, j as i32 / upper.w))
                    .filter(|&at| w.pools.place(at).is_none())
                    .map(|at| w.heap_room(at)).sum();
                let cells = crate::tuning::wet::CELLS.pow(2) as f32 / crate::tuning::heaps::HIGH;
                (spare > (gap + 0.5) * cells).then_some((i, q))
            })?;
            Some((seed, source, landing))
        }).expect("a room two levels down with country rock above it");

        let mut w = World::new(seed, crate::Delver::ALL[0]).with_breaks();
        assert!(w.below_wakes());
        let (from, middle, to) = (w.floor.place, PlaceId::of(2, w.cycle), PlaceId::of(3, w.cycle));
        let p = (source as i32 % w.floor.w, source as i32 / w.floor.w);
        let o = w.links().lie(from).over(p.0, p.1);
        let (x, y) = (p.0 as f32 + 0.5, p.1 as f32 + 0.5);
        let unchanged = |w: &World| {
            let f = w.shaft_floor(middle).unwrap();
            (f.ground.clone(), f.ceil.clone(), f.opened.clone())
        };
        let before = unchanged(&w);
        let start = w.floor.bed(source);
        let rock_start = w.floor.paving_in_tile(p.0, p.1).iter().fold(start, |z, piece| z.smaller(piece.from[2]));
        let stock = |w: &World| Stuff::ALL.iter().copied().filter(|&of| gem_matter::bank::rests(of).is_some())
            .map(|of| w.pools.owed(of) as f64).sum::<f64>();
        let old_stock = stock(&w);
        assert_eq!(w.floor_opens(&[source], false), 0);
        assert!(w.floor.bed(source) < start && w.sights().is_empty(), "the first cut is only a pit");
        let area = crate::tuning::wet::CELLS.pow(2) as f64 / crate::tuning::heaps::HIGH as f64;
        let paid = stock(&w);
        assert!(paid > old_stock);
        assert!(((paid - old_stock) / area - (((rock_start * BORE_STEPS).ceil() / BORE_STEPS) - w.floor.bed(source)) as f64).abs() < 0.0001);
        let mut w = World::resume(&w.save_exact()).expect("the partial bore saves");
        assert!(w.floor.walls.paving_gone(source) && w.floor.paving_in_tile(p.0, p.1).is_empty());
        assert_eq!(w.floor.bare_at(x, y), w.floor.bed(source));
        assert_eq!(stock(&w), paid);
        let mut full = w.clone();
        let before_cut = full.floor.bed(source);
        let apron = full.floor.beside(source).flat_map(|i| full.pools.tile(i as i32 % full.floor.w, i as i32 / full.floor.w)).collect::<Vec<_>>();
        for &at in &apron { full.pools.put(at, Stuff::Water, 1.); }
        assert_eq!(full.floor_bitten(source, 0.15, Default::default()), Some("There is nowhere for the spoil to go."));
        assert_eq!(full.floor.bed(source), before_cut);
        assert!(full.links().holes.is_empty());
        for _ in 0..160 {
            if w.links().hole_at(from, x, y) { break; }
            assert_eq!(w.floor_bitten(source, crate::tuning::picks::AT_MOST, Default::default()), None,
                "seed {seed}, column {o:?}, depth {}", w.floor.bed(source));
            for _ in 0..60 { w.ground_step(); }
        }
        let [hole] = w.links().holes.as_slice() else {
            panic!("seed {seed}, column {o:?}: only the excavated shaft should open, ground {start} → {}, found {:?}",
                w.floor.bed(source), w.links().holes);
        };
        let hole = *hole;
        assert_eq!((hole.over, hole.under, hole.x, hole.y), (from, to, o.0, o.1));
        assert_eq!(unchanged(&w), before);
        assert!(w.floor.floor_hole(source));
        let mut w = World::resume(&w.save_exact()).expect("the linked shaft saves");
        assert!(w.floor.excavated(source) && w.floor.paving_in_tile(p.0, p.1).is_empty());
        let views = w.sights();
        assert_eq!(views.len(), 1);
        assert_eq!((views[0].to, views[0].down), (to, true));
        let lower = w.shaft_floor(to).unwrap();
        assert!(lower.roof_hole((landing.1 * lower.w + landing.0) as usize));
        // The saved heaps have already been checked. Clear the approach before
        // testing traversal independently of a rim collapsing into the opening.
        for at in apron.into_iter().chain(w.pools.tile(p.0, p.1)) {
            if let Some(i) = w.pools.place(at) { w.pools.lift(at, w.pools.cells[i].deep); }
        }
        w.mounds_lie();
        w.rebuild();
        w.mobs.clear();
        w.sets_down(x, y);
        w.player.safe_until = f32::MAX;
        (w.player.z, w.player.pz) = (start, start);
        assert_eq!(w.floor.bare_at(x, y), w.floor.bed(source));
        for _ in 0..150 {
            if w.floor.place == to { break; }
            w.step(&Input::default());
        }
        let eyes = w.links().lie(w.floor.place).world_of([w.player.x, w.player.y, w.player.z + crate::tuning::EYE_H]);
        assert_eq!(w.floor.place, to, "seed {seed}: eyes {eyes:?}, velocity {}, phase {:?}, shaft {hole:?}, ground {}",
            w.player.vz, w.phase, w.floor.ground_at(w.player.x, w.player.y));
        assert!(w.player.vz < 0.);
        assert_eq!((w.player.x.floor() as i32, w.player.y.floor() as i32), landing);
        let saved = World::resume(&w.save_exact()).expect("the fall in the destination saves");
        assert_eq!(saved.floor.place, to);
        assert!(saved.links().joins(from, to));
    }

    #[test]
    fn a_generated_vault_arena_or_trap_can_be_reached_by_digging() {
        let (mut w, tile, mouth) = (0..8).find_map(|seed| {
            let mut w = World::new(seed, crate::Delver::ALL[0]).with_breaks();
            if !w.below_wakes() { return None; }
            let to = PlaceId::of(2, w.cycle);
            let lower = w.shaft_floor(to)?;
            let upper = &w.floor;
            let routes = upper.reachable(false);
            let (tile, mouth) = (0..upper.tiles.len()).find_map(|i| {
                let (x, y) = (i as i32 % upper.w, i as i32 / upper.w);
                if !routes[i] || upper.flags[i] & SOLID != 0 || upper.heaps.on(i) || upper.shaft_lip(x, y).is_none() {
                    return None;
                }
                let (_, (x, y)) = w.ground_column(i);
                if !lower.inside(x, y) { return None; }
                let j = (y * lower.w + x) as usize;
                let room = lower.rooms.get(usize::try_from(lower.room_at[j]).ok()?)?;
                (matches!(room.kind, RoomKind::Vault | RoomKind::Arena | RoomKind::Trap)
                    && lower.shaft_landing(j)).then_some((i, j))
            })?;
            Some((w, tile, mouth))
        }).expect("a generated reserved room beneath a reachable floor");
        let from = w.floor.place;
        let to = PlaceId::of(2, w.cycle);
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let at = (x as f32 + 0.5, y as f32 + 0.5);
        let (of, lining) = {
            let lower = w.shaft_floor(to).unwrap();
            (lower.rooms[lower.room_at[mouth] as usize].kind,
                lower.lining.iter().copied().find(|&i| lower.tiles[i as usize].open()).unwrap())
        };
        assert!(w.shaft_floor(to).unwrap().shaft_lined(lining as usize));
        assert!(!w.links().hole_at(from, at.0, at.1));
        for _ in 0..64 {
            if w.links().hole_at(from, at.0, at.1) { break; }
            assert_eq!(w.floor_bitten(tile, crate::tuning::picks::AT_MOST, Default::default()), None);
            for _ in 0..60 { w.ground_step(); }
        }
        assert!(w.floor.floor_hole(tile), "excavation reaches the actual {of:?} underneath");
        let saved = World::resume(&w.save_exact()).unwrap();
        assert!(saved.floor.floor_hole(tile) && saved.shaft_floor(to).unwrap().roof_hole(mouth));
        assert!(saved.sights().iter().any(|s| s.to == to && s.down));
        assert!(saved.shaft_floor(to).unwrap().shaft_lined(lining as usize));
    }

    #[test]
    fn a_pick_reaches_the_hidden_room_through_its_ceiling() {
        let mut w = World::new(6, crate::Delver::ALL[0]).with_breaks();
        w.lab_goes(2);
        let (from, to) = (w.floor.place, PlaceId::of(3, w.cycle));
        let (x, y) = (11.5, 49.5);
        let tile = w.floor.idx(x, y);
        let landing = (23, 83);
        let face = std::f32::consts::FRAC_PI_2;
        assert_eq!(w.ground_column(tile).1, landing);
        assert!(w.floor.reachable(false)[tile]);
        assert!(w.below_wakes());
        let lower = w.shaft_floor(to).unwrap();
        let mouth = (landing.1 * lower.w + landing.0) as usize;
        let room = usize::try_from(lower.room_at[mouth]).expect("the shaft meets a room");
        assert_eq!(lower.rooms[room].kind, RoomKind::Secret);
        assert!(lower.shaft_landing(mouth) && !lower.reachable(false)[mouth]);
        let door = lower.doors.iter().position(|d| d.kind == DoorKind::Crack && (d.room == room || d.other == room)).unwrap();
        let hidden = |f: &Floor| !f.rooms[room].visited && !f.rooms[room].charted;
        let intact = |f: &Floor| f.doors[door].kind == DoorKind::Crack && !f.doors[door].broken && f.doors[door].open == 0.;
        assert!(hidden(lower) && intact(lower));

        w.mobs.clear();
        w.player.safe_until = f32::MAX;
        w.sets_down(x, y - 0.65);
        w.lab_pick();
        for n in 0..120 {
            if w.links().hole_at(from, x, y) { break; }
            if n > 0 && n % 32 == 0 { w.lab_pick(); }
            let drop = w.player.z + crate::tuning::EYE_H - 0.1 - w.floor.ground_at(x, y);
            let aim = Input { aim: Some(face), pitch: -(drop / (x - w.player.x).hypotenuse(y - w.player.y)).arctangent(), ..Default::default() };
            w.player.ready_at = 0.;
            w.step(&Input { attack: true, ..aim });
            for _ in 0..48 { w.step(&aim); }
        }
        let column = w.ground_column(tile).0;
        let h = *w.links().holes.iter().find(|h| (h.over, h.under, h.x, h.y) == (from, to, column.0, column.1))
            .unwrap_or_else(|| panic!("no shaft to the hidden room at ({x},{y}): {}", w.notice));
        assert_eq!(w.floor.place, from);
        assert!(w.floor.floor_hole(tile));
        assert!(w.sights().iter().any(|s| s.to == to && s.down));
        let mut w = World::resume(&w.save_exact()).expect("exact save before exploring the room");
        let lower = w.shaft_floor(to).unwrap();
        assert!(w.floor.floor_hole(tile) && lower.roof_hole(mouth));
        assert!(hidden(lower) && intact(lower));

        let mut entered = 0;
        for _ in 0..120 {
            if w.floor.place == to { break; }
            let my = if w.player.y < y - 0.12 { 0.65 } else { 0. };
            w.step(&Input { aim: Some(face), my, ..Default::default() });
            if w.floor.place == to {
                entered = w.events.iter().filter(|e| e.kind == Ev::EnterRoom && e.n == room as f32).count();
            }
        }
        assert_eq!(w.floor.place, to, "walking over the lip must cross {h:?}");
        assert!(w.player.vz < 0. && w.floor.rooms[room].visited);
        assert_eq!((w.player.x.floor() as i32, w.player.y.floor() as i32), landing);
        assert_eq!(entered, 1);
        assert!(w.deeds.contains(&crate::data::Deed::ThroughWall) && intact(&w.floor));
        let saved = World::resume(&w.save_exact()).expect("exact save inside the hidden room");
        assert_eq!(saved.floor.place, to);
        assert!(saved.floor.rooms[room].visited && intact(&saved.floor));
        assert!(saved.floor.roof_hole(mouth) && saved.shaft_floor(from).unwrap().floor_hole(tile));
        assert!(saved.links().holes.contains(&h));
    }

    #[test]
    fn a_pick_opens_a_saved_way_to_the_crown() {
        let (mut w, tile, landing) = [0, 5, 13, 34, 89].into_iter().find_map(|seed| {
            let mut w = World::new(seed, crate::Delver::ALL[0]).with_breaks();
            w.lab_goes(FLOORS);
            let f = Floor::crown_chamber(w.seed);
            let b = w.lie_found(&f);
            let a = w.lie_here().unwrap();
            let reachable = w.floor.reachable(false);
            let fit = |tile: usize| {
                let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
                let world = a.over(x, y);
                let landing = b.under(world.0, world.1);
                if x <= 1 || !reachable[tile] || !reachable[tile - 1]
                    || !f.inside(landing.0, landing.1) { return None; }
                let j = (landing.1 * f.w + landing.0) as usize;
                if !crown_landing(&f, j) || w.floor.shaft_lip(x, y).is_none()
                    || w.floor.shaft_lip(x - 1, y).is_none()
                    || (w.floor.bed(tile) - w.floor.bed(tile - 1)).abs() > 0.05
                    || [tile, tile - 1].into_iter().any(|i| w.floor.things.iter()
                        .any(|t| !t.gone && w.floor.idx(t.x, t.y) == i)) { return None; }
                let down = w.floor.bed(tile) - f.ceil[j] + (a.nought - b.nought) as f32 / CELLS as f32;
                (down <= 3.2).then_some((tile, landing, down))
            };
            let (tile, landing, _) = (0..w.floor.tiles.len()).filter_map(fit).min_by(|a, b| a.2.against(&b.2))?;
            Some((w, tile, landing))
        }).expect("a clear Crown gallery under an accessible column");
        let from = w.floor.place;
        let to = PlaceId::of(FLOORS + 1, w.cycle);
        let x = (tile as i32 % w.floor.w) as f32;
        let y = (tile as i32 / w.floor.w) as f32 + 0.5;
        w.mobs.clear();
        w.player.max_lives = 9;
        w.player.lives = 9;

        let mut stair = w.clone();
        let exit = stair.floor.things.iter().position(|t| t.kind == ThingKind::Stairs && t.n < crate::ways::UP).unwrap();
        stair.player.gems = stair.toll;
        stair.descend(Some(exit));
        assert_eq!(stair.phase, Phase::Crossroads);
        assert_eq!(stair.floor.place, from);
        stair.face_crown();
        assert_eq!((stair.phase, stair.floor.place), (Phase::Play, from));
        let h = stair.links().holes.iter().find(|h| (h.over, h.under) == (from, to)).copied().unwrap();
        let [sx, sy, sz] = stair.links().lie(from).local_of([h.x as f32 + 0.5, h.y as f32 + 0.5, h.at as f32 / CELLS as f32]);
        stair.sets_down(sx, sy);
        (stair.player.z, stair.player.pz) = (sz + 0.5, sz + 0.5);
        for _ in 0..120 {
            if stair.floor.place == to { break; }
            stair.step(&Input::default());
        }
        assert_eq!((stair.phase, stair.floor.place), (Phase::Play, to));
        assert!(stair.player.vz < 0.);
        assert!(stair.boss.is_some());

        assert!(!w.links().joins(from, to));
        w.sets_down(x - 0.15, y);
        w.lab_pick();
        for n in 0..120 {
            if w.links().joins(from, to) { break; }
            if n > 0 && n % 32 == 0 { w.lab_pick(); }
            let drop = w.player.z + crate::tuning::EYE_H - 0.1 - w.floor.ground_at(x + 0.45, y);
            let input = Input { aim: Some(0.), pitch: -(drop / (x + 0.45 - w.player.x)).arctangent(), ..Default::default() };
            w.player.ready_at = 0.;
            w.step(&Input { attack: true, ..input });
            for _ in 0..48 { w.step(&input); }
        }
        assert!(w.links().joins(from, to), "no Crown shaft at {tile}: {}", w.notice);
        assert_eq!(w.floor.place, from);
        let mut w = World::resume(&w.save_exact()).expect("exact save with the open shaft");
        let h = *w.links().holes.iter().find(|h| (h.over, h.under) == (from, to)).expect("the linked chamber is restored");
        assert!(w.links().awake().any(|id| id == to));
        for _ in 0..120 {
            if w.floor.place == to { break; }
            let mx = if w.player.x < x + 0.35 { 0.65 } else { 0. };
            w.step(&Input { aim: Some(0.), mx, ..Default::default() });
        }
        let at = w.links().lie(w.floor.place).world_of([w.player.x, w.player.y, w.player.z + crate::tuning::EYE_H]);
        assert_eq!(w.floor.place, to, "the delver at {at:?} should fall through {h:?}, vertical speed {}", w.player.vz);
        assert_eq!(w.phase, Phase::Play);
        assert!(w.player.vz < 0., "the delver keeps falling through the opening");
        assert_eq!((w.player.x.floor() as i32, w.player.y.floor() as i32), landing);
        let boss = w.boss.as_ref().expect("the Crown encounter began");
        assert!(w.mobs.iter().any(|m| m.kind == MobKind::Crown && m.max_hp == boss.max));
        let saved = World::resume(&w.save_exact()).expect("exact save inside the Crown");
        assert_eq!(saved.floor.place, to);
        assert!(saved.links().joins(from, to));
        assert_eq!(saved.boss.as_ref().unwrap().hp, boss.hp);
    }

    #[test]
    fn a_cave_dug_upward_opens_the_generated_room_above() {
        let (mut w, tile, upper, ux, uy) = (0..12).find_map(|seed| {
            let mut w = World::new(seed, crate::Delver::ALL[0]).with_breaks();
            w.lab_goes(2);
            w.lab_goes(3);
            let upper = PlaceId::of(2, w.cycle);
            let a = w.links().lie(upper);
            let b = w.links().lie(w.floor.place);
            let offset = (a.nought - b.nought) as f32 / CELLS as f32;
            let f = w.asleep.floor(upper)?.clone();
            for tile in 0..w.floor.tiles.len() {
                let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
                let o = b.over(x, y);
                let (ux, uy) = a.under(o.0, o.1);
                if !w.floor.wild(x, y) { continue; }
                let Some((i, sill)) = f.shaft_lip(ux, uy) else { continue };
                let above = sill + offset;
                if sill >= f.bed(i) || !(0.5..3.).contains(&(above - w.floor.ceil[tile])) { continue; }
                if w.cave_roof_stuff(tile, Default::default()).is_none() { continue; }
                let top = w.floor.beds.top(x, y)? as f32 / crate::beds::TILE as f32;
                if (top - above).abs() <= 0.5 / CELLS as f32 { return Some((w, tile, upper, ux, uy)); }
            }
            None
        }).expect("a generated cave that reaches the floor of a room above");
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let (lx, ly) = (x as f32 + 0.5, y as f32 + 0.5);
        let (ux, uy) = (ux as f32 + 0.5, uy as f32 + 0.5);
        let lower = w.floor.place;
        w.mobs.clear();
        w.lab_stand(lx, ly);
        w.cave_roof_bitten(tile, 0.125);
        w.step(&Input::default());
        assert!(w.links().holes.is_empty(), "a partial cut stays a recess");
        let mut away = w.clone();
        away.lab_wakes();
        assert!(away.walks_over(2), "the player can return upstairs while the cave still exists");
        for mut w in [w, away] {
            let here = w.floor.place;
            for _ in 0..32 {
                if !w.links().holes.is_empty() { break; }
                assert_eq!(w.place_within(lower, |w| w.cave_roof_bitten(tile, 0.25)), Some(()));
            }
            w.step(&Input::default());
            let [hole] = w.links().holes.as_slice() else { panic!("the final cut should open exactly one shaft"); };
            let hole = *hole;
            assert_eq!(w.floor.place, here, "opening a shaft leaves the player where they were");
            assert_eq!((hole.over, hole.under), (upper, lower));
            assert!(w.links().hole_at(upper, ux, uy));
            let lower_plane = (hole.at - w.links().lie(lower).nought) as f32 / CELLS as f32;
            let upper_plane = (hole.at - w.links().lie(upper).nought) as f32 / CELLS as f32;
            let mut back = World::resume(&w.save_exact()).expect("both ends of the new shaft save");
            assert_eq!(back.links().holes, w.links().holes);
            assert_eq!(back.place_within(lower, |w| {
                w.roof_holes().contains(&tile) && w.floor.stands_at([lx, ly, lower_plane + OPEN + 0.05]).is_none()
            }), Some(true));
            assert_eq!(back.place_within(upper, |w| {
                w.floor.stands_at([ux, uy, upper_plane - WELL - 0.05]).is_none()
            }), Some(true));
            if here == lower {
                // A delver propelled up to the opening reaches the same column in the upper room.
                back.player.z = lower_plane + 0.05 - crate::tuning::EYE_H;
                back.player.vz = 1.;
                back.player_goes_through();
                assert_eq!(back.floor.place, upper);
                assert!((back.player.x - ux).abs() < 0.01 && (back.player.y - uy).abs() < 0.01);
            }
        }
    }
    use gem_matter::Stuff;
    use gem_matter::same::Same;
    fn surface_with_room() -> (World, usize, (i32, i32), f32) {
        let mut w = World::above(crate::land::LAND, crate::Delver::ALL[0]);
        w.set_breaks(true);
        let to = PlaceId::of(1, w.cycle);
        let lie = w.links().lie(to);
        let lower = &w.links().awake.iter().find(|l| l.floor.place == to).expect("a generated floor below").floor;
        let (tile, below, roof) = (0..w.floor.tiles.len()).find_map(|i| {
            let f = &w.floor;
            let (x, y) = (i as i32 % f.w, i as i32 / f.w);
            let (a, b) = lie.under(x, y);
            if !lower.inside(a, b) || !f.slopes(i) || f.ceil[i] < crate::land::SKY
                || f.flags[i] & SOLID != 0 || f.deck_over(i).is_some()
                || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i)
                || f.beside(i).filter(|&j| f.tiles[j] == Tile::Floor && f.flags[j] & SOLID == 0).count() < 3 { return None; }
            let j = (b * lower.w + a) as usize;
            let roof = lower.ceil[j] + lie.nought as f32 / CELLS as f32;
            (lower.tiles[j] == Tile::Floor && lower.room_at[j] >= 0 && !crate::picks::shuts(lower, j)
                && lower.door_at[j] < 0 && lower.flags[j] & SOLID == 0 && (1.2..=3.0).contains(&(f.ground[i] - roof)))
                .then_some((i, (a, b), roof))
        }).expect("a natural patch above a generated room");
        (w, tile, below, roof)
    }

    /// A reachable lip and the clear part of the next floor in the same world column.
    fn shaft_site(w: &World, lower: &Floor, below: Lie) -> Option<(usize, (f32, f32), (i32, i32))> {
        let f = &w.floor;
        let here = w.links().lie(f.place);
        let walked = f.steps((w.player.x, w.player.y));
        let reached = lower.reachable(false);
        let clear = |ground: &Floor, at: usize| {
            ground.tiles[at] == Tile::Floor && ground.flags[at] & SOLID == 0
                && ground.door_at[at] < 0 && ground.deck_over(at).is_none()
                && !ground.things.iter().any(|t| !t.gone && ground.idx(t.x, t.y) == at)
        };
        let face = |x: i32, y: i32| (x as f32 + 0.5, y as f32 + 0.5);
        (0..f.tiles.len()).filter_map(|tile| {
            let at = (tile as i32 % f.w, tile as i32 / f.w);
            let center = face(at.0, at.1);
            let (x, y) = here.over(at.0, at.1);
            let landing = below.under(x, y);
            if walked[tile] == u16::MAX || !lower.inside(landing.0, landing.1)
                || !clear(f, tile) || w.links().hole_at(f.place, center.0, center.1)
                || w.pools.at(center.0, center.1).is_some() { return None; }
            let j = (landing.1 * lower.w + landing.0) as usize;
            if !reached[j] || !clear(lower, j)
                || if lower.depth == FLOORS + 1 { !crown_landing(lower, j) } else { crate::picks::shuts(lower, j) } {
                return None;
            }

            let gap = f.bed(tile) - lower.ceil[j] + (here.nought - below.nought) as f32 / CELLS as f32;
            if f.shaft_lip(at.0, at.1).is_none() || !(0.5..=4.5).contains(&gap) { return None; }
            let stand = [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().find_map(|(dx, dy)| {
                let (x, y) = (at.0 + dx, at.1 + dy);
                if !f.inside(x, y) { return None; }
                let j = (y * f.w + x) as usize;
                let (x, y) = face(x, y);
                (walked[j] < u16::MAX && clear(f, j) && w.pools.at(x, y).is_none()
                    && (f.ground_at(x, y) - f.ground_at(center.0, center.1)).abs() <= 0.3).then_some((x, y))
            })?;
            Some((gap, (tile, stand, landing)))
        }).min_by(|a, b| a.0.against(&b.0)).map(|(_, site)| site)
    }

    fn pick_swing(w: &mut World, (x, y): (f32, f32)) {
        let place = w.floor.place;
        let (dx, dy) = (x - w.player.x, y - w.player.y);
        let drop = w.player.z + w.player.eyes() - 0.1 - w.floor.ground_at(x, y);
        let aim = Input { aim: Some(dy.arctangent2(dx)), pitch: -(drop / dx.hypotenuse(dy)).arctangent(), ..Default::default() };
        w.step(&Input { attack: true, ..aim });
        for _ in 0..48 {
            if w.floor.place != place || w.links().hole_at(place, x, y) { break; }
            w.step(&aim);
        }
    }

    fn descend_from_first_floor_to_crown(w: &mut World, surface: Hole) {
        let mut cuts = vec![surface];
        for depth in 1..=FLOORS {
            assert_eq!(w.depth, depth);
            let from = w.floor.place;
            let to = PlaceId::of(depth + 1, w.cycle);
            assert!(w.below_wakes(), "seed {}: survey beneath floor {depth}", w.seed);
            let lower = w.shaft_floor(to).expect("the surveyed floor is awake");
            let (tile, stand, landing) = shaft_site(w, lower, w.links().lie(to)).unwrap_or_else(|| {
                panic!("seed {}: no reachable alignment from floor {depth} at ({:.2}, {:.2}) to depth {}, survey {:?}",
                    w.seed, w.player.x, w.player.y, lower.depth, w.links().lie(to))
            });
            let center = ((tile as i32 % w.floor.w) as f32 + 0.5, (tile as i32 / w.floor.w) as f32 + 0.5);
            let column = w.ground_column(tile).0;
            assert!(!w.links().hole_at(from, center.0, center.1));

            // Start at the reachable lip and swing the held pick at the same column as it deepens.
            w.mobs.clear();
            w.player.max_lives = 20;
            w.player.lives = 20;
            let face = (center.1 - stand.1).arctangent2(center.0 - stand.0);
            let (s, c) = face.sine_cosine();
            w.sets_down(center.0 - c * 0.65, center.1 - s * 0.65);
            w.lab_pick();
            for swing in 0..120 {
                if w.links().hole_at(from, center.0, center.1) { break; }
                if swing > 0 && swing % 32 == 0 { w.lab_pick(); }
                pick_swing(w, center);
                assert_eq!(w.floor.place, from, "the stance remains beside the cut");
            }
            let cut = *w.links().holes.iter().find(|h| (h.over, h.under, h.x, h.y) == (from, to, column.0, column.1))
                .unwrap_or_else(|| panic!("no pick shaft beneath floor {depth}, tile {tile}, seed {}: {}", w.seed, w.notice));
            cuts.push(cut);
            for _ in 0..180 {
                if w.floor.place == to { break; }
                let walk_to = |offset: f32| if offset.abs() < 0.15 { 0. } else { offset.signum() * 0.65 };
                w.step(&Input { mx: walk_to(center.0 - w.player.x), my: walk_to(center.1 - w.player.y), ..Default::default() });
            }
            let eyes = w.links().lie(w.floor.place).world_of([w.player.x, w.player.y, w.player.z + crate::tuning::EYE_H]);
            assert_eq!(w.floor.place, to, "from floor {depth}: eyes {eyes:?}, speed {}, shaft {cut:?}", w.player.vz);
            assert_eq!(w.phase, Phase::Play, "crossing from floor {depth} stays in play");
            assert!(w.player.vz < 0. && eyes[2] < cut.at as f32 / CELLS as f32,
                "from floor {depth}: the delver should cross the shaft in free fall, eyes {eyes:?}, speed {}, shaft {cut:?}", w.player.vz);
            assert_eq!((w.player.x.floor() as i32, w.player.y.floor() as i32), landing, "mapped landing from floor {depth}");
        }
        let saved = World::resume(&w.save_exact()).expect("exact save after crossing four linked floors");
        assert_eq!(saved.depth, FLOORS + 1);
        assert!(saved.boss.is_some(), "the Crown encounter survives the save");
        assert_eq!(saved.mobs.iter().filter(|m| m.kind == MobKind::Crown && !m.gone).count(), 1);
        assert_eq!(cuts.len(), (FLOORS + 1) as usize);
        assert!(cuts.iter().all(|cut| saved.links().holes.contains(cut)));
    }

    #[test]
    fn a_courtyard_shaft_reaches_a_room_below_country_rock() {
        let (seed, tile, landing) = (crate::land::LAND..crate::land::LAND + 16).find_map(|seed| {
            let mut w = World::above(seed, crate::Delver::ALL[0]).with_breaks();
            w.below_wakes().then_some(())?;
            w.level_fits(2, |_, _, _| Some(()))?;
            let first = PlaceId::of(1, w.cycle);
            let second = PlaceId::of(2, w.cycle);
            let middle = w.shaft_floor(first)?;
            let lower = w.shaft_floor(second)?;
            let (a, b, c) = (w.lie_here()?, w.links().lie(first), w.links().lie(second));
            let (tile, landing) = (0..w.floor.tiles.len()).find_map(|tile| {
                let f = &w.floor;
                if !f.yard_paving(tile) || f.heaps.on(tile) || f.flags[tile] & SOLID != 0
                    || f.deck_over(tile).is_some() || f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == tile) { return None; }
                let o = a.over(tile as i32 % f.w, tile as i32 / f.w);
                if !matches!(shaft_column(middle, b, o, 1), Shaft::Rock) { return None; }
                let Shaft::Room(mouth) = shaft_column(lower, c, o, 2) else { return None; };
                let (x, y) = mouth.at;
                let i = (y * lower.w + x) as usize;
                if lower.floor_hole(i) || lower.roof_hole(i) { return None; }
                Some((tile, mouth.at))
            })?;
            Some((seed, tile, landing))
        }).expect("a courtyard flag with country rock above a generated room on depth two");

        let mut w = World::above(seed, crate::Delver::ALL[0]).with_breaks();
        let (source, middle, to) = (w.floor.place, PlaceId::of(1, w.cycle), PlaceId::of(2, w.cycle));
        assert!(w.shaft_floor(to).is_none());
        let SurfaceMouth { mouth, sill, .. } = w.surface_mouth(tile, Default::default()).expect("the surface finds an unvisited room through solid country rock");
        assert_eq!((mouth.place, mouth.at), (to, landing));
        assert!(w.below_wakes());
        let p = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let spot = (p.0 as f32 + 0.5, p.1 as f32 + 0.5);
        let world = w.ground_column(tile).0;
        let old_holes = w.links().holes.len();
        let other_ceiling = w.shaft_floor(middle).unwrap().ceil.clone();
        let original = w.floor.bed(tile);
        for _ in 0..3 {
            if w.floor.yard_backing(tile) { break; }
            let mut splinters = w.splinter_room();
            let removed = w.cut_paving(p, false, |_, _, _| 3, &mut splinters);
            for (of, n) in Stuff::ALL.into_iter().zip(removed).filter(|(_, n)| *n > 0) {
                w.paving_spoil(spot.0, spot.1, false, of, n, 0.);
            }
        }
        assert!(w.floor.yard_backing(tile), "the flags give way before the backing");
        let top = w.floor.bed(tile);
        assert_eq!(w.surface_sill(tile, Default::default()), Some(sill));
        assert!(top - sill > 2. * WHOLE);
        assert!(w.yard_bed_hewn(tile, 0.5, Some(sill), true).is_none());
        let partial = w.floor.bed(tile);
        assert!(sill < partial && partial < top);
        assert_eq!(w.links().holes.len(), old_holes);

        let mut w = World::resume(&w.save_exact()).expect("the unfinished shaft saves");
        assert_eq!(w.floor.bed(tile), partial);
        assert_eq!(w.surface_sill(tile, Default::default()), Some(sill));
        for _ in 0..120 {
            if w.links().hole_at(source, spot.0, spot.1) { break; }
            // Lift the spoil from the working apron between cuts so no pile fills the shaft.
            for y in p.1 - 2..=p.1 + 2 { for x in p.0 - 2..=p.0 + 2 {
                w.pools.drain(x, y, f32::MAX, |s| gem_matter::bank::rests(s).is_some());
            } }
            w.mounds_lie();
            assert_eq!(w.yard_bed_hewn(tile, 0.5, Some(sill), true), None, "bed {} above sill {sill}", w.floor.bed(tile));
        }
        let hole = *w.links().holes.iter().find(|h| (h.over, h.under, h.x, h.y) == (source, to, world.0, world.1))
            .unwrap_or_else(|| panic!("seed {}, {p:?}: no shaft to {landing:?} with bed {} and sill {sill}", w.seed, w.floor.bed(tile)));
        assert_eq!(w.links().holes.len(), old_holes + 1);
        assert_eq!(w.shaft_floor(middle).unwrap().ceil, other_ceiling);
        let mut w = World::resume(&w.save_exact()).expect("the finished shaft saves");
        assert!(w.floor.floor_hole(tile));
        assert!(w.sights().iter().any(|s| s.to == to && s.down));
        let lower = w.shaft_floor(to).unwrap();
        assert!(lower.roof_hole((landing.1 * lower.w + landing.0) as usize));
        w.mobs.clear();
        w.sets_down(spot.0, spot.1);
        w.player.safe_until = f32::MAX;
        (w.player.z, w.player.pz) = (original, original);
        for _ in 0..230 {
            if w.floor.place == to { break; }
            w.step(&Input::default());
        }
        assert_eq!(w.floor.place, to, "the player falls through {hole:?}");
        assert_eq!((w.player.x.floor() as i32, w.player.y.floor() as i32), landing);
    }

    #[test]
    fn a_courtyard_pick_opens_only_the_grains_it_cuts_in_the_deep_roof() {
        use gem_matter::GRAIN;
        let (mut w, tile, (px, py)) = World::lab_yard_bore().expect("a courtyard column over a generated depth-two slab");
        let mouth = w.shaft_below(tile).unwrap();
        let source = w.floor.place;
        let (a, b) = mouth.at;
        let x = tile as i32 % w.floor.w;
        let (lx, ly) = (a as f32 + px.fract(), b as f32 + py.fract());
        let sill = w.bore_cap(mouth).sill();
        assert!(w.floor.yard_backing(tile) && !w.floor.excavated(tile));
        let volume = |w: &World| {
            w.shaft_floor(mouth.place).unwrap().roof_grains(a, b).unwrap().into_iter().flatten().count()
        };
        let before = volume(&w);
        let (sx, sy) = (if px.fract() < 0.5 { x as f32 + 0.82 } else { x as f32 + 0.18 }, py);
        w.mobs.clear();
        w.sets_down(sx, sy);
        w.player.safe_until = f32::MAX;
        w.lab_pick();
        pick_swing(&mut w, (px, py));
        assert_eq!(volume(&w), before, "the last soil still takes the first blow");
        assert!(w.floor.bed(tile) <= sill + GRAIN / 4., "the pick reaches the roof");
        assert!(!w.links().hole_at(source, px, py));

        let mut w = World::resume(&w.save_exact()).expect("the exposed roof remains attached at reload");
        w.lab_pick();
        for _ in 0..28 {
            if w.floor.place != source || w.floor.shaft_port(tile, false).is_some() { break; }
            pick_swing(&mut w, (px, py));
        }
        let port = w.floor.shaft_port(tile, false).unwrap_or_else(|| {
            panic!("seed {} at ({px},{py}), sill {sill}, bed {}, remaining {}/{before}: {}",
                w.seed, w.floor.bed(tile), volume(&w), w.notice)
        });
        assert!(port.contains(px, py) && port.bounds[2] - port.bounds[0] < 1.);
        assert!(!w.floor.floor_hole(tile));
        let remaining = volume(&w);
        assert!(remaining > 0 && remaining < before);

        let saved = World::resume(&w.save_exact()).unwrap_or_else(|| panic!("both mouths and the surrounding cap save: {}", w.save_why_not()));
        assert!(saved.floor.excavated(tile));
        assert_eq!(volume(&saved), remaining);
        let lower = saved.shaft_floor(mouth.place).unwrap();
        let i = (b * lower.w + a) as usize;
        assert!(lower.shaft_port(i, true).unwrap().contains(lx, ly));
        assert!(lower.stands_at([lx, ly, mouth.roof + GRAIN * 0.5]).is_none());
        let intact = lower.roof_pieces(a, b).into_iter().find(|p| p.from[2] >= mouth.roof).unwrap();
        assert!(lower.stands_at(std::array::from_fn(|k| (intact.from[k] + intact.to[k]) * 0.5)).is_some());
    }

    #[test]
    fn paved_courtyard_reaches_crown_through_four_new_shafts() {
        use gem_matter::{GRAIN, Stuff};

        let center = |x: i32, y: i32| (x as f32 + 0.5, y as f32 + 0.5);
        let point = |f: &Floor, i: usize| center(i as i32 % f.w, i as i32 / f.w);
        let (left, top, wide, high) = crate::land::YARD;
        let mut surveyed = Vec::new();
        let site = (crate::land::LAND..crate::land::LAND + 16).find_map(|seed| {
            let mut w = World::above(seed, crate::Delver::ALL[0]).with_breaks();
            let from = w.floor.place;
            let to = PlaceId::of(1, w.cycle);
            if !w.below_wakes() {
                surveyed.push(format!("{seed}: L1 did not wake"));
                return None;
            }
            let above = w.links().lie(from);
            let below = w.links().lie(to);
            let lower = w.shaft_floor(to)?;
            let reachable = lower.reachable(false);
            let dry = |x, y| {
                let f = &w.floor;
                if !f.inside(x, y) { return false; }
                let i = (y * f.w + x) as usize;
                let (x, y) = center(x, y);
                f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.door_at[i] < 0
                    && f.deck_over(i).is_none() && !f.floor_hole(i) && !f.heaps.on(i) && w.pools.at(x, y).is_none()
            };
            let (mut paved, mut rooms, mut rims) = (0, 0, 0);
            let mut least_gap = f32::INFINITY;
            let site = (top + 1..top + high - 1).flat_map(|y| (left + 1..left + wide - 1).map(move |x| (x, y)))
                .filter_map(|(x, y)| {
                    let f = &w.floor;
                    let tile = (y * f.w + x) as usize;
                    if !dry(x, y) || !f.yard_paving(tile)
                        || !f.flags(x, y).iter().any(|b| b.of == Stuff::Stone && b.still != crate::paving::Still::Gone) { return None; }
                    paved += 1;
                    let (u, v) = above.over(x, y);
                    let (a, b) = below.under(u, v);
                    if !lower.inside(a, b) { return None; }
                    let j = (b * lower.w + a) as usize;
                    if lower.tiles[j] != Tile::Floor || lower.room_at[j] < 0
                        || lower.flags[j] & SOLID != 0 || lower.door_at[j] >= 0 || lower.deck_over(j).is_some()
                        || crate::picks::shuts(lower, j)
                        || lower.things.iter().any(|t| !t.gone && lower.idx(t.x, t.y) == j) { return None; }
                    rooms += 1;
                    let gap = f.bed(tile) - lower.ceil[j] + (above.nought - below.nought) as f32 / CELLS as f32;
                    least_gap = least_gap.smaller(gap);
                    let roof = crate::tuning::beds::ROOF as f32 / crate::beds::TILE as f32;
                    if gap < roof + 0.6 { return None; }
                    let rim = [(x - 1, y), (x, y - 1), (x + 1, y), (x, y + 1)];
                    let lip = rim.into_iter().filter(|&(a, b)| dry(a, b))
                        .find(|&(a, b)| f.yard_paving((b * f.w + a) as usize))?;
                    if rim.into_iter().filter(|&(a, b)| dry(a, b)).count() < 2 { return None; }
                    rims += 1;
                    Some(((!reachable[j], gap), (tile, lip, (a, b))))
                }).min_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.against(&b.0.1)));
            surveyed.push(format!("{seed}: {paved} paved, {rooms} over a clear room, {rims} with a lip and spoil space, smallest gap {least_gap:.2}"));
            let (_, site) = site?;
            let sill = w.surface_sill(site.0, Default::default())?;
            Some((w, site.0, site.1, site.2, sill))
        });
        let (mut w, tile, lip, landing, sill) = site.unwrap_or_else(|| {
            panic!("no intact courtyard paving over a clear first-floor room: {}", surveyed.join("; "))
        });

        let from = w.floor.place;
        let to = PlaceId::of(1, w.cycle);
        let before = w.floor.bed(tile);
        let below = w.links().lie(to);
        let old_holes = w.links().holes.len();
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let (px, py) = point(&w.floor, tile);
        let (sx, sy) = center(lip.0, lip.1);
        let face = (py - sy).arctangent2(px - sx);
        let old_flag = [px, py, before - GRAIN * 0.5];
        assert_eq!(w.ground_column(tile).1, landing);
        assert!(w.floor.stands_in([px - 0.4, py - 0.4, before - GRAIN], [px + 0.4, py + 0.4, before], false)
            .pieces.iter().any(|p| p.of == Stuff::Stone && p.kind == crate::pieces::Kind::Laid));

        let (s, c) = face.sine_cosine();
        w.sets_down(px - c * 0.65, py - s * 0.65);
        w.mobs.clear();
        w.lab_pick();
        // Sweep across the paving so a narrow chipped pocket does not take every swing.
        let spots = [0., -0.28, 0.28].into_iter().flat_map(|across| {
            [0., -0.26, 0.26].map(|along| (px + c * along - s * across, py + s * along + c * across))
        });
        for (swing, spot) in spots.cycle().take(120).enumerate() {
            if swing > 0 && swing % 32 == 0 { w.lab_pick(); }
            pick_swing(&mut w, spot);
            if swing == 0 { assert_eq!(w.floor.bed(tile), before, "the first swing only scars the paving"); }
            if w.floor.yard_backing(tile) { break; }
        }
        let backing = w.floor.bed(tile);
        let scars = w.floor.walls.paving_cut(tile, false);
        let hit = w.floor_ahead(2.);
        assert!(w.floor.yard_backing(tile) && sill < backing && backing < before,
            "the pick cleared paving at seed {}, ({x},{y}), from {before:.2} to {backing:.2}, sill {sill:.2}, {} cut columns, deepest {:?}, last aim {:?}, loose cover {}: {}",
            w.seed, scars.len(), scars.iter().map(|p| p[2]).max(), hit, w.floor.heaps.on(tile), w.notice);
        assert!(w.floor.stands_at(old_flag).is_none(), "the old paving is no longer there");
        assert_eq!(w.links().holes.len(), old_holes, "clearing flags still leaves solid backing");
        let mut w = World::resume(&w.save_exact()).expect("the exposed backing survives a save");
        assert_eq!(w.floor.bed(tile), backing);
        assert!(w.floor.stands_at([px, py, backing - 0.05]).is_some());
        w.lab_pick();
        // Descend into the growing pit so the exposed rock stays within reach of the pick.
        for _ in 0..120 {
            let steer = |d: f32| (d * 4.).clamp(-0.65, 0.65);
            w.step(&Input { mx: steer(px - w.player.x), my: steer(py - w.player.y), ..Default::default() });
        }
        assert_eq!(w.floor.idx(w.player.x, w.player.y), tile);
        let mut reached_rock = false;
        for swing in 0..360 {
            if w.links().hole_at(from, px, py) { break; }
            assert_eq!(w.floor.place, from);
            if swing > 0 && swing % 32 == 0 { w.lab_pick(); }
            let cover = |(x, y)| w.floor.ground_at(x, y) - w.floor.bare_at(x, y);
            let aim = [(-0.36, -0.36), (0.36, -0.36), (-0.36, 0.36), (0.36, 0.36)].into_iter().map(|(dx, dy)| (px + dx, py + dy))
                .min_by(|&a, &b| cover(a).against(&cover(b))).unwrap();
            pick_swing(&mut w, aim);
            if !reached_rock && w.floor.place == from && w.floor.bed(tile) < backing - GRAIN {
                assert_eq!(w.links().holes.len(), old_holes, "the excavated backing still contains solid rock");
                reached_rock = true;
            }
        }
        assert!(reached_rock, "ordinary swings reach the bed beneath the flags");
        let (a, b) = w.ground_column(tile).0;
        let hole = *w.links().holes.iter().find(|h| (h.over, h.under, h.x, h.y) == (from, to, a, b))
            .unwrap_or_else(|| panic!("no shaft from seed {}, courtyard ({x},{y}), from {backing:.2} to {:.2} over sill {sill:.2}; feet {:?}, aim {:?}, loose cover {}, phase {:?}: {}",
                w.seed, w.floor.bed(tile), (w.player.x, w.player.y, w.player.z), w.floor_ahead(2.), w.floor.heaps.on(tile), w.phase, w.notice));
        assert_eq!((hole.w, hole.h), (1, 1));
        assert_eq!(w.links().holes.len(), old_holes + 1);
        assert_eq!(w.links().lie(to), below);
        let mut w = World::resume(&w.save_exact()).expect("the linked courtyard reloads");
        assert!(w.links().holes.contains(&hole));
        assert!(w.floor.floor_hole(tile));
        let z = w.floor.bed(tile);
        assert!(w.floor.stands_in([px - 0.1, py - 0.1, z - 0.1], [px + 0.1, py + 0.1, z + 0.1], true).pieces.is_empty());

        assert_eq!(w.place_within(to, |w| {
            let (x, y) = center(landing.0, landing.1);
            let i = w.floor.idx(x, y);
            let z = w.floor.ceil[i];
            w.floor.roof_hole(i) && w.floor.stands_in([x - 0.1, y - 0.1, z - 0.1], [x + 0.1, y + 0.1, z + 0.1], true).pieces.is_empty()
        }), Some(true));
        let sight = w.sights().into_iter().find(|s| s.to == to && s.down).expect("the lower room is visible from the courtyard");
        let height = (hole.at - w.links().lie(from).nought) as f32 / CELLS as f32;
        assert!(sight.open.contains(&([x as f32, y as f32, 1., 1.], height)));

        for _ in 0..180 {
            if w.floor.place == to { break; }
            let step = |d: f32| if d.abs() < 0.15 { 0. } else { d.signum() * 0.65 };
            w.step(&Input { mx: step(px - w.player.x), my: step(py - w.player.y), ..Default::default() });
        }
        assert_eq!(w.floor.place, to, "seed {}, the player at ({}, {}, {}) walks from ({sx}, {sy}) toward ({px}, {py}) and falls through at {height}; phase {:?}, velocity {}, floor {}, swim {}, climb {}",
            w.seed, w.player.x, w.player.y, w.player.z, w.phase, w.player.vz, w.floor.ground_at(w.player.x, w.player.y), w.player.motion.swim, w.player.climbing());
        assert!(w.player.vz < 0.);
        assert_eq!((w.player.x.floor() as i32, w.player.y.floor() as i32), landing);
        descend_from_first_floor_to_crown(&mut w, hole);
    }

    #[test]
    fn a_surface_cut_reaches_the_room_it_was_dug_over() {
        let (w, tile, (a, b), roof) = surface_with_room();
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let to = PlaceId::of(1, w.cycle);
        let lie = w.links().lie(to);
        let from = w.floor.place;
        let before = w.floor.ground[tile];
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let mut unvisited = w.clone();
        unvisited.sim.links = Default::default();
        unvisited.sim.links.breaks = true;
        for mut w in [w, unvisited] {
            let old_holes = w.links().holes.len();
            assert_eq!(w.soil_bitten(tile, 0.5, Default::default()), None);
            assert_eq!(w.links().holes.len(), old_holes, "a shallow cut stays a pit");
            for _ in 0..10 {
                if w.links().hole_at(from, px, py) { break; }
                assert_eq!(w.soil_bitten(tile, 0.5, Default::default()), None);
            }
            let hole = *w.links().holes.iter().find(|h| (h.over, h.x, h.y) == (from, x, y))
                .unwrap_or_else(|| panic!("no shaft after digging from {before} to {} over a roof at {roof}", w.floor.ground[tile]));
            assert_eq!((hole.under, hole.w, hole.h), (to, 1, 1));
            assert_eq!(w.links().lie(to), lie);
            assert!(w.floor.ground[tile] < roof);
            assert!(w.lost.iter().all(|l| l.figure != gem_matter::Figure::Slab), "the excavated soil became spoil");
            assert_eq!(w.place_within(to, |w| w.roof_holes().contains(&((b * w.floor.w + a) as usize))), Some(true));
            let mut w = World::resume(&w.save_exact()).expect("the new shaft is saved");
            assert!(w.links().holes.contains(&hole));
            (w.player.x, w.player.y, w.player.z) = (px, py, roof + 0.5);
            (w.player.px, w.player.py, w.player.pz) = (px, py, roof + 0.5);
            for _ in 0..180 {
                w.step(&Input::default());
                if w.depth == 1 { break; }
            }
            assert_eq!(w.floor.place, to, "the player actually descends through the cut");
        }
    }

    #[test]
    fn a_spring_drains_into_a_new_surface_shaft() {
        let (mut w, tile, (a, b), _) = surface_with_room();
        let from = w.floor.place;
        let to = PlaceId::of(1, w.cycle);
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        for _ in 0..10 {
            if w.links().hole_at(from, px, py) { break; }
            assert_eq!(w.soil_bitten(tile, 0.5, Default::default()), None);
        }
        assert!(w.links().hole_at(from, px, py));
        let source = w.floor.beside(tile).find(|&j| w.floor.tiles[j] == Tile::Floor && w.floor.flags[j] & SOLID == 0).unwrap();
        let (sx, sy) = (source as i32 % w.floor.w, source as i32 / w.floor.w);
        w.floor.springs = vec![crate::stream::Spring { x: sx, y: sy, wide: 1, high: None, deep: 0.20 }];
        w.stream_look();
        w.sets_down(sx as f32 + 0.5, sy as f32 + 0.5);
        let shaft_foot = |x: f32, y: f32| (x - a as f32 - 0.5).abs() < 1.5 && (y - b as f32 - 0.5).abs() < 1.5;
        let liquid = |w: &mut World, stuff| w.place_within(to, |w| {
            let pooled = if stuff == Stuff::Oil {
                // The rest of the generated floor can have its own oil and leaking lamps.
                w.pools.cells.iter().filter(|c| {
                    let (x, y) = w.pools.spot(c.at);
                    shaft_foot(x, y)
                }).map(|c| {
                    (if c.stuff == stuff { c.deep } else { 0. }) + c.under.filter(|(s, _)| *s == stuff).map_or(0., |(_, deep)| deep)
                }).sum()
            } else { w.pools.all_of(stuff) };
            let flying = w.grains.iter().filter(|g| g.stuff == stuff && (stuff != Stuff::Oil || shaft_foot(g.x, g.y))).count() as f32 * crate::tuning::wet::DROP;
            (pooled, flying)
        }).expect("the floor below the shaft is awake");
        let (water, drops) = liquid(&mut w, Stuff::Water);
        let before = water + drops;
        let (oil_below, oil_drops_below) = liquid(&mut w, Stuff::Oil);
        assert_eq!((oil_below, oil_drops_below), (0., 0.));
        let oil = 1.37;
        w.pour(Stuff::Oil, sx as f32 + 0.5, sy as f32 + 0.5, oil);
        assert!(w.streams.adrift.iter().any(|a| a.stuff == Stuff::Oil));
        w.place_within(to, |w| w.air_add(Stuff::Ash, a as f32 + 0.5, b as f32 + 0.5, 0.9)).unwrap();
        let mut back = World::resume(&w.save_exact()).expect("the spring and the shaft were saved");
        for world in [&mut w, &mut back] {
            assert!(world.streams.at(&world.floor, px, py).is_some_and(|r| r.to.is_none()), "the course ends at the shaft");
            assert!(!world.streams.falls.iter().any(|fall| {
                ((fall.x + fall.dir.0 * 0.5).floor() as i32, (fall.y + fall.dir.1 * 0.5).floor() as i32) == (x, y)
            }), "the spring is falling to a fake landing on the surface");
            let (mut most, mut oil_pool, mut smoke) = (before, 0f32, 0f32);
            for _ in 0..180 {
                world.step(&Input::default());
                let (water, drops) = liquid(world, Stuff::Water);
                most = most.larger(water + drops);
                let (pooled, flying) = liquid(world, Stuff::Oil);
                assert!(pooled + flying <= oil + 1e-4, "oil was duplicated: {pooled} + {flying}");
                oil_pool = oil_pool.larger(pooled);
                if world.floor.place == from { smoke = smoke.larger(world.air_of(Stuff::Ash, px, py)); }
            }
            assert!(most > before + 2., "the stream itself reaches the room below: {before} to {most}");
            assert!(smoke > 0.02, "air from the room rises out of the shaft: {smoke}");
            assert!(oil_pool > 0.8, "most of the oil settles as usable liquid below: {oil_pool}");
        }
    }

    #[test]
    fn a_spring_carries_water_and_oil_through_a_narrow_courtyard_shaft() {
        let (mut w, tile, (x, y)) = World::lab_yard_bore().expect("a courtyard pit above a laid roof");
        let from = w.floor.place;
        let to = w.shaft_below(tile).unwrap().place;
        for _ in 0..24 {
            if w.floor.shaft_port(tile, false).is_some() { break; }
            w.lab_laid_bore_strike(x, y);
        }
        let port = w.floor.shaft_port(tile, false).expect("a narrow opening");
        let (a, b) = (x.floor() as i32, y.floor() as i32);
        let (cx, cy) = (a as f32 + 0.5, b as f32 + 0.5);
        assert!(port.contains(x, y) && !port.contains(cx, cy));
        w.floor.springs = vec![crate::stream::Spring { x: a, y: b, wide: 1, high: None, deep: crate::tuning::stream::STANDS }];
        w.stream_look();
        assert!(w.streams.at(&w.floor, x, y).is_some_and(|r| r.to.is_none()));
        w.sets_down(cx, cy);
        w.player.safe_until = f32::MAX;
        w.pour(Stuff::Oil, cx, cy, 1.);
        assert!(w.streams.adrift.iter().any(|a| a.stuff == Stuff::Oil && a.much >= 1.));
        let mut w = World::resume(&w.save_exact()).expect("the spring, oil and aperture survive a save");
        let up = w.links().lie(from);
        let down = w.links().lie(to);
        let mut passed = [false; 2];
        for _ in 0..700 {
            w.step(&Input::default());
            assert_eq!(w.floor.place, from, "the intact rim still holds the player");
            let Some(seen) = w.place_within(to, |w| {
                [Stuff::Water, Stuff::Oil].map(|stuff| w.grains.iter().filter(|g| g.stuff == stuff).any(|g| {
                    let [sx, sy, _] = up.local_of(down.world_of([g.x, g.y, 0.]));
                    port.contains(sx, sy)
                }))
            }) else { panic!("the shaft keeps its receiving room awake") };
            for (passed, seen) in passed.iter_mut().zip(seen) { *passed |= seen; }
            if passed == [true; 2] { break; }
        }
        assert_eq!(passed, [true; 2], "water and floating oil both cross within the cut");
        assert!(w.streams.adrift.iter().filter(|a| a.stuff == Stuff::Oil).map(|a| a.much).sum::<f32>() < 1.);
    }

    #[test]
    fn a_bomb_leaves_the_hand_above_a_dug_shaft_and_bursts_below() {
        let (mut w, tile, (a, b), roof) = surface_with_room();
        let from = w.floor.place;
        let to = PlaceId::of(1, w.cycle);
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let spot = (x as f32 + 0.5, y as f32 + 0.5);
        for _ in 0..10 {
            if w.links().hole_at(from, spot.0, spot.1) { break; }
            assert_eq!(w.soil_bitten(tile, 0.5, Default::default()), None);
        }
        let sight = w.sights().into_iter().find(|s| s.to == to && s.down).expect("the generated room is visible from above");
        assert!(sight.open.contains(&([x as f32, y as f32, 1., 1.], roof)));
        let neighbor = w.floor.beside(tile).find(|&j| w.floor.tiles[j] == Tile::Floor && w.floor.flags[j] & SOLID == 0).unwrap();
        let (dx, dy) = (x - neighbor as i32 % w.floor.w, y - neighbor as i32 / w.floor.w);
        w.sets_down(spot.0 - dx as f32 * 0.68, spot.1 - dy as f32 * 0.68);
        w.player.face = (dy as f32).arctangent2(dx as f32);
        w.sim.pitch = -1.3;
        let item = crate::data::Item::Bomb;
        w.player.put_in(item);
        let slot = w.player.find(item).unwrap();
        let hand = w.player.z + crate::tuning::tossing::HIGH;
        assert!(w.throw_shown(slot, 1).iter().filter(|g| w.links().hole_at(from, g.x, g.y))
            .all(|g| g.h + w.floor.ground_at(g.x, g.y) >= roof),
            "the preview ends at the opening instead of marking an impact on the placeholder ground");
        assert!(w.throw_item(slot, 1).is_empty());
        let id = w.floor.things.iter().find(|t| crate::tossing::thrown_bomb(t) && t.on && !t.gone).unwrap().id;
        let release = w.lost.iter().find(|l| l.goods() == Some(id)).unwrap().at;
        assert_eq!((release.0.floor() as i32, release.1.floor() as i32), (x, y), "the hand extends over the opening");
        let absolute = w.floor.ground_at(release.0, release.1) + release.2;
        assert!((absolute - hand).abs() < 1e-4, "the release jumped from hand height {hand} to {absolute}");

        let mut w = World::resume(&w.save_exact()).expect("the flight and opening are saved");
        let removed = |w: &mut World| w.place_within(to, |w| {
            let width = w.floor.w;
            w.floor.paving_cuts().filter(|(i, roof, _)| {
                let (x, y) = (*i as i32 % width, *i as i32 / width);
                !roof && (x - a).abs() <= 2 && (y - b).abs() <= 2
            }).flat_map(|(_, _, cuts)| cuts.iter()).map(|g| g[2]).sum::<i32>()
        }).unwrap();
        let before = removed(&mut w);
        let mut arrived = false;
        let mut burst = false;
        for _ in 0..240 {
            w.step(&Input::default());
            assert_eq!(w.floor.place, from, "the thrower remains above");
            arrived |= w.place_within(to, |w| w.floor.things.iter().any(|t| crate::tossing::thrown_bomb(t) && !t.gone && t.on)).unwrap();
            burst = w.links().beyond.iter().any(|(place, e)| *place == to && e.kind == crate::Ev::Boom &&
                (e.x - a as f32 - 0.5).abs() < 2. && (e.y - b as f32 - 0.5).abs() < 2.);
            if burst { break; }
        }
        assert!(arrived && burst, "the armed bomb must cross and detonate in the generated room");
        let after = removed(&mut w);
        assert!(after > before, "the detonation removes generated paving grains near the shaft landing");
        let mut resumed = World::resume(&w.save_exact()).expect("the blast cuts are saved");
        assert_eq!(removed(&mut resumed), after);
    }

    #[test]
    fn a_thrown_bomb_drops_a_sandy_roof_in_an_unvisited_room_and_saves_the_fall() {
        use crate::beds::TILE;
        use crate::flow::Why;
        use crate::heights::Go;

        let mut counts = [0; 4];
        let fixture = [133, 134, 135, 136, 188, 0, 5, 13, 34, 89].into_iter().find_map(|seed| {
            [2, 1].into_iter().find_map(|depth| {
                let mut w = World::new(seed, crate::Delver::ALL[0]).with_breaks();
                if depth == 2 { w.lab_goes(depth); }
                if !w.below_wakes() { return None; }
                let from = w.floor.place;
                let to = PlaceId::of(depth + 1, w.cycle);
                let here = w.links().lie(from);
                let below = w.links().lie(to);
                let walked = w.floor.reachable(false);
                let lower = w.shaft_floor(to)?;
                let reached = lower.reachable(false);
                let mut sites = vec![];
                for hole in 0..lower.tiles.len() {
                    let (a, b) = (hole as i32 % lower.w, hole as i32 / lower.w);
                    if !reached[hole] || !lower.wild(a, b) || lower.door_at[hole] >= 0
                        || lower.deck_over(hole).is_some() || lower.flags[hole] & SOLID != 0
                        || crate::picks::shuts(lower, hole) { continue; }
                    counts[0] += 1;
                    let world = below.over(a, b);
                    let (x, y) = here.under(world.0, world.1);
                    let Some((tile, _)) = w.floor.shaft_lip(x, y) else { continue };
                    if !walked[tile] || w.floor.flags[tile] & SOLID != 0
                        || w.floor.things.iter().any(|t| !t.gone && w.floor.idx(t.x, t.y) == tile) { continue; }
                    let gap = w.floor.bed(tile) - lower.ceil[hole] + (here.nought - below.nought) as f32 / CELLS as f32;
                    if !(1.2..=4.5).contains(&gap) { continue; }
                    counts[1] += 1;
                    let center = (x as f32 + 0.5, y as f32 + 0.5);
                    for (dx, dy) in [(-1, 0), (0, -1), (1, 0), (0, 1)] {
                        let stand = (center.0 - dx as f32 * 0.68, center.1 - dy as f32 * 0.68);
                        let Some((lip, _)) = w.floor.shaft_lip(x - dx, y - dy) else { continue };
                        if !walked[lip] || w.floor.flags[lip] & SOLID != 0 || w.watery(stand.0, stand.1)
                            || w.floor.feet(lip, tile) != Go::Walk { continue; }
                        let (u, v) = (a + dx, b + dy);
                        if !lower.wild(u, v) { continue; }
                        let roof = (v * lower.w + u) as usize;
                        let Ok(room) = usize::try_from(lower.room_at[roof]) else { continue };
                        if lower.room_at[hole] != room as i16 || lower.rooms[room].visited
                            || lower.flags[roof] & SOLID != 0 || lower.deck_over(roof).is_some()
                            || crate::picks::shuts(lower, roof) || lower.feet(hole, roof) != Go::Walk { continue; }
                        counts[2] += 1;
                        let height = lower.ceil[roof] - lower.ground[hole];
                        if height > crate::tuning::shove::ROOF_REACH { continue; }
                        sites.push((height, tile, center, stand, (dx, dy), (u, v), hole, roof, room));
                    }
                }
                // A close, low roof needs less of the blast. Survey only such candidates.
                sites.sort_by(|a, b| a.0.against(&b.0));
                for (_, tile, center, stand, aim, (u, v), hole, roof, room) in sites {
                    let of = w.place_within(to, |w| {
                        if w.floor.paving_stuff(u as f32 + 0.5, v as f32 + 0.5, true).is_some()
                            || w.beam_over(u as f32 + 0.5, v as f32 + 0.5).is_some() { return None; }
                        w.cave_roof_stuff(roof, Default::default())?;
                        counts[3] += 1;
                        let bed = w.floor.beds.over(u, v).first()?;
                        (bed.of.row().heaps == Stuff::Sand).then_some(bed.of)
                    }).flatten();
                    if let Some(of) = of { return Some((w, tile, center, stand, aim, (u, v), hole, roof, room, of)); }
                }
                None
            })
        });
        let (mut w, tile, center, stand, (dx, dy), roof_at, mouth, roof, room, of) = fixture
            .unwrap_or_else(|| panic!("no generated sandy roof: {} cave landings, {} aligned shafts, {} adjacent roofs, {} beds surveyed",
                counts[0], counts[1], counts[2], counts[3]));
        let from = w.floor.place;
        let to = PlaceId::of(w.depth + 1, w.cycle);
        w.mobs.clear();
        w.sets_down(stand.0, stand.1);
        for _ in 0..40 {
            if w.links().hole_at(from, center.0, center.1) { break; }
            let refused = w.floor_bitten(tile, crate::tuning::picks::AT_MOST, Default::default());
            assert!(refused.is_none(), "seed {} floor {}: the cut over {roof_at:?} refused: {refused:?}", w.seed, w.depth);
            for _ in 0..45 { w.step(&Input::default()); }
        }
        assert!(w.links().hole_at(from, center.0, center.1), "seed {} floor {}: no opening over {roof_at:?}", w.seed, w.depth);
        w.sets_down(stand.0, stand.1);
        w.player.face = (dy as f32).arctangent2(dx as f32);
        let item = crate::data::Item::Bomb;
        w.player.put_in(item);
        let slot = w.player.find(item).unwrap();
        // Where it lies as the fuse ends, and how high.
        let lies = |mut w: World, look: f32| {
            w.sim.pitch = look;
            assert!(w.throw_item(slot, 1).is_empty());
            let mut last = None;
            for _ in 0..360 {
                w.step(&Input::default());
                let at = w.place_within(to, |w| {
                    let i = w.floor.things.iter().position(crate::tossing::armed_bomb)?;
                    let (x, y) = (w.floor.things[i].x, w.floor.things[i].y);
                    Some((x, y, w.floor.ground_at(x, y) + w.bomb_height(i), w.floor.ceil[roof]))
                }).flatten();
                if at.is_none() && last.is_some() { break; }
                last = at;
            }
            last.unwrap_or_else(|| panic!("thrown at {look}, the lit bomb reaches the lower room"))
        };
        // A blast is weaker by the way it goes and by the height of the roof, and the last of it takes no whole grain. So the throw is chosen
        // by where the bomb lies, and not by what comes down.
        let mut lay = vec![];
        let look = [-1., -1.45, -1.48, -1.4, -1.35, -1.3].into_iter().find(|&look| {
            let (x, y, z, top) = lies(w.clone(), look);
            let far = (x - roof_at.0 as f32 - 0.5).hypotenuse(y - roof_at.1 as f32 - 0.5);
            let left = 1. - far / crate::tuning::BOMB_RADIUS - (top - z) / crate::tuning::shove::ROOF_REACH;
            lay.push((look, x, y, z, left));
            left > 0.05
        }).unwrap_or_else(|| panic!("seed {} from floor {}: no throw lies near enough to the roof {roof_at:?}: {lay:?}", w.seed, w.depth));
        w.sim.pitch = look;
        assert!(w.throw_item(slot, 1).is_empty());

        let fuse = |w: &mut World| w.place_within(to, |w| {
            w.floor.things.iter().find(|t| crate::tossing::armed_bomb(t)).map(|t| t.t)
        }).flatten();
        let armed = (0..120).find_map(|_| { w.step(&Input::default()); fuse(&mut w) })
            .expect("the lit bomb reaches the lower room");
        let (x, y) = (0..w.floor.tiles.len()).filter(|&i| w.floor.tiles[i] == Tile::Floor && w.floor.flags[i] & SOLID == 0)
            .map(|i| ((i as i32 % w.floor.w) as f32 + 0.5, (i as i32 / w.floor.w) as f32 + 0.5))
            .find(|&(x, y)| !w.links().near(from, x, y) && !w.watery(x, y)).expect("an open place beyond the shaft");
        w.sets_down(x, y);
        let mut w = World::resume(&w.save_exact()).expect("the fuse is saved while the delver is away");
        assert_eq!(fuse(&mut w), Some(armed));

        let mut boom = None;
        let mut flying = false;
        for _ in 0..240 {
            w.step(&Input::default());
            assert_eq!(w.floor.place, from, "the delver remains above the unvisited room");
            if let Some((_, e)) = w.links().beyond.iter().find(|(id, e)| *id == to && e.kind == Ev::Boom) { boom = Some((e.x, e.y)); }
            assert!(!w.links().near(from, w.player.x, w.player.y));
            let (in_air, visited) = w.place_within(to, |w| {
                let in_air = w.floor.beds.lumps.iter().any(|l| l.of == of && l.much > 0 && w.floor.beds.at(l.col) == roof_at);
                (in_air, w.floor.rooms[room].visited)
            }).unwrap();
            assert!(!visited, "the room has had only the bomb as a visitor");
            flying |= in_air;
            if boom.is_some() && flying { break; }
        }
        assert!(boom.is_some() && flying,
            "seed {} from floor {}: roof {roof_at:?} ({of:?}), detonation {boom:?}, airborne roof material {flying}", w.seed, w.depth);

        let snapshot = |w: &mut World| w.place_within(to, |w| {
            let beds = &w.floor.beds;
            (beds.lumps.clone(), beds.books(of), beds.given(of), w.pools.all_of(Stuff::Sand),
                w.pools.over(Stuff::Sand), w.pools.gone(Stuff::Sand, Why::Lost), w.floor.feet(mouth, roof), w.floor.rooms[room].visited)
        });
        let during = snapshot(&mut w).expect("the room is awake while the roof is falling");
        assert!(during.1.0 > during.2 && during.1.0 == during.1.1, "released material is accounted for before it settles");
        let saved = w.save_exact();
        let mut restored = World::resume(&saved).expect("an exact save with roof material in flight");
        if !restored.links().awake().any(|id| id == to) {
            let mut probe = w.clone();
            let floor = probe.sim.links.awake.iter().find(|l| l.floor.place == to).unwrap().clone();
            probe.place_lays(floor);
            (probe.fate, probe.phase) = (Default::default(), Phase::Play);
            let (x, y) = probe.floor.start;
            (probe.player.x, probe.player.y, probe.player.px, probe.player.py, probe.player.room) = (x, y, x, y, -2);
            panic!("seed {}, from depth {}, restored depth {}, links {} to {}, lower floor: {}", w.seed, w.depth,
                restored.depth, w.links().holes.len(), restored.links().holes.len(), probe.save_why_not());
        }
        assert_eq!(snapshot(&mut restored), Some(during.clone()), "the room and its moving debris survived reload");
        for world in [&mut w, &mut restored] { for _ in 0..360 { world.step(&Input::default()); } }
        let after = snapshot(&mut w).expect("the room is awake after settlement");
        assert_eq!(snapshot(&mut restored), Some(after.clone()), "the same material settles and the same routes remain");
        assert!(after.2 > during.2, "sand-producing roof material settled: {} to {} in {TILE}ths", during.2, after.2);
        assert_eq!(after.1.0, after.1.1);
        assert_eq!(after.4, 0., "the sand balances in the heap ledger");
        assert_eq!(after.5, during.5, "settling did not discard sand");
        assert!(!after.7, "the lower room remains unvisited after settlement");
    }

    #[test]
    fn an_offscreen_bomb_opens_the_rest_of_a_deep_bore() {
        let mut w = World::new(0, crate::Delver::ALL[0]).with_breaks();
        let tile = w.lab_bore_site().expect("a paved tile above a deeper chamber");
        let source = w.floor.place;
        let mouth = w.shaft_below(tile).unwrap();
        assert_eq!(mouth.place, PlaceId::of(3, w.cycle));
        assert!(!w.lab_open_ground(tile) && w.floor.excavated(tile));
        let from = w.links().lie(source);
        let to = w.links().lie(mouth.place);
        let p = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let column = from.over(p.0, p.1);
        let lower = w.shaft_floor(mouth.place).unwrap();
        let cap = lower.roof_pieces(mouth.at.0, mouth.at.1).iter().fold(mouth.roof, |z, piece| z.larger(piece.to[2]));
        let sill = cap + (to.nought - from.nought) as f32 / CELLS as f32;
        // Prepare the last fraction of the cut with room on the apron for its spoil.
        let bed = ((sill + 0.06) * BORE_STEPS).ceil() / BORE_STEPS;
        w.floor.sink(tile, w.floor.bed(tile) - bed);
        for (x, y) in (p.1 - 3..=p.1 + 3).flat_map(|y| (p.0 - 3..=p.0 + 3).map(move |x| (x, y))) {
            w.pools.drain(x, y, f32::MAX, |s| gem_matter::bank::rests(s).is_some());
        }
        w.mounds_lie();
        let spot = (p.0 as f32 + 0.5, p.1 as f32 + 0.5);
        w.lab_bomb(spot.0, spot.1);
        w.floor.things.last_mut().unwrap().t = crate::tuning::DT * 0.5;
        let stair = w.floor.things.iter().position(|t| t.kind == ThingKind::Stairs).unwrap();
        assert!(w.stair_shaft(stair), "the generated stair keeps the two floors connected");
        let stair_hole = w.links().holes[0];
        assert!(w.walks_over(2));
        let player = w.floor.place;
        w.phase = Phase::Play;
        w.player.safe_until = f32::MAX;
        let mut w = World::resume(&w.save_exact()).expect("the bomb and nearly finished bore save");
        assert!(w.links().awake().any(|floor| floor == source));
        assert!(w.links().near(player, w.player.x, w.player.y));
        assert!(!w.links().hole_at(source, spot.0, spot.1));
        for _ in 0..60 {
            w.step(&Input::default());
            if w.links().hole_at(source, spot.0, spot.1) { break; }
        }
        assert_eq!(w.floor.place, player);
        let source_floor = w.shaft_floor(source).expect("the bore's floor stays awake");
        assert!(source_floor.things.iter().any(|t| t.kind == ThingKind::Bomb && (t.x, t.y) == spot && t.gone));
        let [_, hole] = w.links().holes.as_slice() else { panic!("the bomb should link one additional shaft, bore {bed} to {}", source_floor.bed(tile)); };
        let hole = *hole;
        assert_eq!((hole.over, hole.under, hole.x, hole.y), (source, mouth.place, column.0, column.1));
        let upper_port = source_floor.shaft_port(tile, false).expect("pressure opened the cleared patch");
        assert!(upper_port.contains(spot.0, spot.1));
        assert!(!source_floor.floor_hole(tile), "the uncut floor around the bore remains");
        let (x, y) = mouth.at;
        let lower = w.shaft_floor(mouth.place).unwrap();
        let lower_tile = (y * lower.w + x) as usize;
        let lower_port = lower.shaft_port(lower_tile, true).expect("the real ceiling has the other mouth");
        assert!(lower_port.contains(x as f32 + 0.5, y as f32 + 0.5));
        assert!(!lower.roof_hole(lower_tile));
        let z = cap + gem_matter::GRAIN;
        assert!(lower.stands_at([x as f32 + 0.5, y as f32 + 0.5, z]).is_none());
        let rim = [0.03125, 0.96875].into_iter().flat_map(|u| {
            [0.03125, 0.96875].map(|v| [x as f32 + u, y as f32 + v, z])
        }).find(|p| !lower_port.contains(p[0], p[1])).expect("the blast leaves a rim inside the tile");
        assert!(lower.stands_at(rim).is_some(), "uncut backing beyond the actual opening still blocks");
        assert!(w.sim.bore_cuts.is_empty());
        let saved = World::resume(&w.save_exact()).expect("the offscreen breach saves");
        assert_eq!(saved.links().holes, vec![stair_hole, hole]);
        assert_eq!(saved.floor.place, player);
        assert_eq!(saved.shaft_floor(source).unwrap().shaft_port(tile, false).unwrap().bounds, upper_port.bounds);
        assert_eq!(saved.shaft_floor(mouth.place).unwrap().shaft_port(lower_tile, true).unwrap().bounds, lower_port.bounds);
    }

    #[test]
    fn an_offscreen_bomb_can_open_the_last_of_a_surface_cut() {
        let (mut w, tile, (a, b), roof) = surface_with_room();
        let sill = w.surface_sill(tile, Default::default()).unwrap();
        // Start with a nearly completed excavation and clear spoil space for the actual blast.
        let bed = sill + 0.08;
        w.floor.sink(tile, w.floor.bed(tile) - bed);
        let source = w.floor.place;
        let (x, y) = (tile as i32 % w.floor.w, tile as i32 / w.floor.w);
        let spot = (x as f32 + 0.5, y as f32 + 0.5);
        assert!(!w.links().hole_at(source, spot.0, spot.1));
        w.lab_under();
        let below = w.floor.place;
        let existing = w.links().holes[0];
        let (bx, by) = w.links().lie(below).under(existing.x, existing.y);
        w.sets_down(bx as f32 + 0.5, by as f32 + 0.5);
        w.phase = Phase::Play;
        w.place_within(source, |w| {
            for b in y - 3..=y + 3 { for a in x - 3..=x + 3 {
                w.pools.drain(a, b, f32::MAX, |s| gem_matter::bank::rests(s).is_some());
            } }
            w.lab_bomb(spot.0, spot.1);
            w.floor.things.last_mut().unwrap().t = crate::tuning::DT * 0.5;
        }).expect("the surface stays awake");
        let old_holes = w.links().holes.len();
        for _ in 0..60 {
            w.step(&Input::default());
            if w.links().holes.len() > old_holes { break; }
        }
        assert_eq!(w.floor.place, below, "the player stayed below");
        let (after, spent, soil) = w.place_within(source, |w| {
            let spent = w.floor.things.iter().any(|t| t.kind == ThingKind::Bomb && t.x == spot.0 && t.y == spot.1 && t.gone);
            (w.floor.bed(tile), spent, (w.floor.tile(spot.0, spot.1), w.soil_bed(tile), w.pools.at(spot.0, spot.1)))
        }).expect("the blasted surface is awake");
        assert!(spent, "the bomb detonated offscreen");
        let hole = *w.links().holes.iter().find(|h| (h.over, h.x, h.y) == (source, x, y))
            .unwrap_or_else(|| panic!("no shaft after the blast lowered {bed} to {after}, with roof at {roof}, soil {soil:?}"));
        assert_eq!(hole.under, below);
        assert_eq!(hole.at as f32 / CELLS as f32, roof);
        assert!(w.roof_holes().contains(&((b * w.floor.w + a) as usize)));
        let count = w.links().holes.len();
        w.place_within(source, |w| w.surface_opens(tile)).unwrap();
        assert_eq!(w.links().holes.len(), count, "a second request leaves one opening");
        let back = World::resume(&w.save_exact()).expect("both places are saved");
        assert!(back.links().holes.contains(&hole), "the new shaft survives reloading");
    }

    /// The ground has gone and somebody takes the stair all the same: it is the first time they are there, as if there were no hole, and not a second one
    /// when they fall there later.
    #[test]
    fn whoever_takes_the_stair_beside_a_hole_begins_that_floor_once() {
        let begun = World::lab_breaks(0);
        let (mut by, mut hole) = (begun.clone(), begun);
        let tile = hole.floor.things.iter().find(|t| t.kind == ThingKind::Slab).map(|t| hole.floor.idx(t.x, t.y)).unwrap();
        assert_eq!(hole.floor_opens(&[tile], true), 1);
        assert_eq!(hole.links().firsts.len(), 1);
        for w in [&mut by, &mut hole] { w.lab_goes(2); assert_eq!(w.depth, 2); }
        assert!(hole.links().firsts.is_empty(), "it has been told");
        let told = |w: &World| { let mut o = crate::pack::Out::default(); crate::pack::Pack::put(&w.odds, &mut o); (o.0, w.player.keys, w.player.kits, w.player.ill.to_bits(), w.player.owed) };
        assert!(told(&by) == told(&hole), "the same beginning by the stair, hole or no hole");
    }
    #[test]
    fn falling_floor_keeps_its_generated_material() {
        let mut w = World::lab_breaks(0);
        let (x, y) = w.floor.things.iter().find(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y)).unwrap();
        let tile = w.floor.idx(x, y);
        let top = w.floor.ground[tile];
        let laid = w.floor.stands_in([x.floor(), y.floor(), top - 0.3], [x.floor() + 1., y.floor() + 1., top], true);
        let drops = w.lost.len();
        assert_eq!(w.floor_opens(&[tile], true), 1);
        let slab = w.lost[drops..].iter().find(|l| l.figure == gem_matter::Figure::Slab).expect("a floor slab fell");
        let plan = gem_matter::plan(slab.figure);
        let mut count = 0;
        for i in crate::shards::held(&slab.body) {
            let slot = &plan.slots[i];
            let V(x, y, z) = slab.parts[slot.part as usize].put(slot.at);
            let ground = w.floor.ground_at(slab.at.0, slab.at.1);
            let piece = laid.at([x, y, z + ground]).expect("the falling grain came from the floor's old volume");
            assert_eq!(slab.body.skin[i].stuff, piece.of, "the grain keeps its material");
            count += 1;
        }
        assert!(count > 0);
        let back = World::resume(&w.save_exact()).unwrap();
        let after = back.lost.iter().find(|l| l.id == slab.id).expect("the debris is saved");
        assert!(crate::shards::held(&after.body).eq(crate::shards::held(&slab.body)));
        assert!(crate::shards::held(&slab.body).all(|i| after.body.skin[i].stuff == slab.body.skin[i].stuff));
    }
    #[test]
    fn a_generated_shaft_has_no_floor_or_ceiling_across_it() {
        let mut w = World::lab_breaks(0);
        let (x, y) = w.floor.things.iter().find(|t| t.kind == ThingKind::Slab).map(|t| (t.x, t.y)).unwrap();
        let i = w.floor.idx(x, y);
        let before = w.floor.bed(i) - 0.05;
        assert!(w.floor.stands_at([x, y, before]).is_some(), "there is a floor before it breaks");
        assert_eq!(w.floor_opens(&[i], true), 1);
        let hole = w.links().holes.iter().find(|h| h.over == w.floor.place).unwrap();
        let below = hole.under;
        let (a, b) = w.links().lie(below).under(hole.x, hole.y);
        let above_is_open = |w: &World| {
            let z = w.floor.bed(i) - 0.05;
            assert!(w.floor.stands_at([x, y, z]).is_none(), "the shaft must not have a second floor at its transfer depth");
            let all = w.floor.stands_in([x - 0.1, y - 0.1, z - 0.1], [x + 0.1, y + 0.1, before + 0.1], true);
            assert!(all.pieces.is_empty(), "a volume survey must see the same opening");
        };
        let below_is_open = |w: &mut World| {
            let (x, y) = (a as f32 + 0.5, b as f32 + 0.5);
            let z = w.floor.ceil_at(x, y);
            assert!(w.floor.stands_at([x, y, z + 0.05]).is_none(), "the shaft must not acquire a second ceiling");
            assert!(w.floor.stands_in([x - 0.1, y - 0.1, z - 0.1], [x + 0.1, y + 0.1, z + 0.15], true).pieces.is_empty());
        };
        above_is_open(&w);
        assert_eq!(w.place_within(below, below_is_open), Some(()));
        let mut back = World::resume(&w.save_exact()).unwrap();
        above_is_open(&back);
        assert_eq!(back.place_within(below, below_is_open), Some(()));
    }
    /// Whoever opens a floor asks one function. Where a room lies under it, it is open after so many times as there is rock between, or at once if the way
    /// was dug before; where none does it is a pit and stays one. What lay there is below, once.
    #[test]
    fn a_floor_opens_onto_what_is_under_it_and_nowhere_else() {
        for through in [true, false] {
            let mut w = World::lab_breaks(0);
            w.mobs.clear();
            let here = w.floor.clone();
            let me = here.idx(w.player.x, w.player.y);
            let bare = |t: &usize| { let (x, y) = ((*t as i32 % here.w) as f32 + 0.5, (*t as i32 / here.w) as f32 + 0.5); here.tiles[*t] == Tile::Floor && here.door_at[*t] < 0 && me != *t && !here.things.iter().any(|k| here.idx(k.x, k.y) == *t && !k.gone) && here.room_of(x, y) >= 0 };
            let to = PlaceId::of(w.depth + 1, w.cycle);
            assert!(w.below_wakes());
            let (a, b) = (w.lie_here().expect("it is asked for"), w.links().lie(to));
            let open: Vec<(usize, bool)> = (0..here.tiles.len()).filter(bare).map(|t| {
                let o = a.over(t as i32 % here.w, t as i32 / here.w);
                let q = b.under(o.0, o.1);
                (t, w.links().awake.iter().find(|l| l.floor.place == to).is_some_and(|l| l.floor.inside(q.0, q.1) && l.floor.tiles[(q.1 * l.floor.w + q.0) as usize].open()))
            }).collect();
            for under in [true, false] {
                // Somebody stands beside it: what goes on at a hole that nobody is near waits until somebody is.
                let beside = |t: usize| [t - 1, t + 1].into_iter().find(|k| open.iter().any(|o| o.0 == *k));
                let Some((tile, by)) = open.iter().filter(|o| o.1 == under).find_map(|o| Some((o.0, beside(o.0)?))) else { panic!("this floor has none where that is {under}") };
                w.sets_down((by as i32 % here.w) as f32 + 0.5, (by as i32 / here.w) as f32 + 0.5);
                let (x, y) = ((tile as i32 % here.w) as f32 + 0.5, (tile as i32 / here.w) as f32 + 0.5);
                let gem = w.floor.add_thing(ThingKind::Gem, x, y, here.room_of(x, y).max(0) as usize).id;
                let gems = |w: &mut World, id: PlaceId| w.place_within(id, |w| w.floor.things.iter().filter(|t| t.kind == ThingKind::Gem && !t.gone).count()).unwrap();
                let from = w.floor.place;
                let (above, below) = (gems(&mut w, from), gems(&mut w, to));
                let mut last = w.floor.ground[tile];
                let times = (1..=if under { 12 } else { 6 }).find(|_| {
                    let open = w.floor_opens(&[tile], through) == 1;
                    assert!(w.floor.ground[tile] < last, "it is lower each time");
                    last = w.floor.ground[tile];
                    open
                });
                assert_eq!(times.is_some(), under, "{times:?} times, and a room under it: {under}");
                assert!(!through || !under || times == Some(1), "a way that is dug is open at once: {times:?}");
                // It falls there as everything does, and is in one of the two in every step.
                for _ in 0..60 { if !under || gems(&mut w, to) > below { break; } w.step(&Input::default()); assert_eq!(gems(&mut w, from) + gems(&mut w, to), above + below); }
                assert_eq!((gems(&mut w, from), gems(&mut w, to)), if under { (above - 1, below + 1) } else { (above, below) }, "gem {gem}");
                if under { assert_eq!(w.floor_opens(&[tile], through), 0, "what is open is not opened again"); }
                // The roof under it is out like any other: it bears nothing, and what is left beside it lies as it was built.
                if under {
                    let q = { let o = a.over(tile as i32 % here.w, tile as i32 / here.w); b.under(o.0, o.1) };
                    w.place_within(to, |w| { let i = (q.1 * w.floor.w + q.0) as usize; assert!(w.building.fallen.contains(&i) && w.floor.roof_was(i) < w.floor.ceil[i]); });
                }
                println!("through {through}, a room under it {under}: open after {times:?}");
                for _ in 0..30 { w.step(&Input::default()); }
                for id in [from, to] { assert_eq!(w.place_within(id, |w| w.audit()), Some(Ok(()))); }
            }
        }
        // Where floors do not break nothing happens at all.
        let mut w = World::new(3, crate::data::Delver::ALL[0]);
        let (tile, was) = (w.floor.idx(w.player.x, w.player.y), w.floor.ground.clone());
        assert_eq!(w.floor_opens(&[tile], true), 0);
        assert!(w.floor.ground == was && !w.links().on());
    }
}
