//! How a place looks that nobody built. The rules go by tiles, and so does what is drawn; but the corners of the tiles are moved
//! about as `Form` says, so that no wall runs straight and none stands plumb, and the roof hangs as the ground lies. Its surface is
//! on the page of `pages`, a strip to a face, as `rock` in core tells it, and `rock.wgsl` reads it there.

use crate::level::{CEILING, CEILINGS, EDGES, FLOOR, SUNK, Slab, WALL, WATER, bent, leans, lifts, snap, solid};
use gem_core::form::Form;
use crate::fields::Face;
use crate::pages::Pages;
use gem_core::land::Soil;
use gem_core::map::{Floor, Tile};
use gem_core::rock::{GROUND, ROOF};
use gem_core::sod::LUMPS;

/// What a slab says in `meta[3]` when nobody made what it shows.
pub(crate) const CAVE: u8 = 253;
/// A cave wall whose damage is drawn by the surviving geometry. See rock.wgsl.
const CUT: u8 = 64;
/// Rows of lumps a strip has more of at a time, so that a hand's breadth dug out of the ground does not ask for another.
const STEP: i32 = 8;
/// The corners of a tile.
const AT: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)];

pub(crate) const CUT_SIDES: [(i32, i32); 4] = [(-1, 0), (0, -1), (1, 0), (0, 1)];
const CUT_WIDTH: f32 = 1. / gem_core::land::BORE_GRID as f32;

/// The horizontal rock exposed by a bore uses the same survey as the next cut.
pub(crate) fn bore_floor(f: &Floor, at: (i32, i32), bed: f32, cap: Option<&gem_core::breach::BoreRoof>, slabs: &mut Vec<Slab>, pages: &mut Pages) {
    use gem_core::land::BORE_GRID;
    let ends = pages.face(Face { at, side: GROUND, low: 0, high: LUMPS, soil: Soil::Rock });
    if let Some(cap) = cap { return crate::bore_roof::draw(f, at, bed, cap, ends, slabs); }
    let put = |x, y, z, size, slabs: &mut Vec<Slab>| slabs.push(Slab { pos: [x, y, z, z], size,
        meta: [FLOOR, 0, 0, CAVE], ends, ..Default::default() });
    let (x, y) = (at.0 as f32, at.1 as f32);
    let tile = (at.1 * f.w + at.0) as usize;
    let port = f.shaft_port(tile, false);
    if !f.bore_has_pockets(tile) && port.is_none() { return put(x, y, bed, [1.; 2], slabs); }
    const N: usize = BORE_GRID as usize;
    let width = CUT_WIDTH;
    let center = |u: usize, v: usize| (x + (u as f32 + 0.5) * width, y + (v as f32 + 0.5) * width);
    let mut drawn = [[false; N]; N];
    let low: [[f32; N]; N] = std::array::from_fn(|v| std::array::from_fn(|u| {
        let (cx, cy) = center(u, v);
        if let Some(port) = port.filter(|p| p.contains(cx, cy)) {
            drawn[v][u] = true;
            port.surface
        } else { f.bore_bed(cx, cy).unwrap_or(bed) }
    }));
    // Merge coplanar tops so a lone cut adds a handful of quads.
    for v in 0..N { for u in 0..N {
        if drawn[v][u] { continue; }
        let z = low[v][u];
        let right = (u + 1..N).find(|&a| drawn[v][a] || low[v][a] != z).unwrap_or(N);
        let bottom = (v + 1..N).find(|&b| (u..right).any(|a| drawn[b][a] || low[b][a] != z)).unwrap_or(N);
        for row in &mut drawn[v..bottom] { row[u..right].fill(true); }
        put(x + u as f32 * width, y + v as f32 * width, z, [(right - u) as f32 * width, (bottom - v) as f32 * width], slabs);
    } }
    for (v, row) in low.iter().enumerate() { for (u, &cut) in row.iter().enumerate() {
        let (u, v) = (u as i32, v as i32);
        let (x, y) = (x + width * u as f32, y + width * v as f32);
        let (cx, cy) = (x + width * 0.5, y + width * 0.5);
        if cut >= bed { continue; }
        for (side, (dx, dy)) in CUT_SIDES.into_iter().enumerate() {
            let (px, py) = (cx + dx as f32 * width, cy + dy as f32 * width);
            let high = if (0..BORE_GRID).contains(&(u + dx)) && (0..BORE_GRID).contains(&(v + dy)) {
                low[(v + dy) as usize][(u + dx) as usize]
            } else if f.inside(px.floor() as i32, py.floor() as i32) && f.floor_hole(f.idx(px, py)) { cut }
            else { f.bare_at(px, py).min(bed) };
            let wall = (x + (dx > 0) as u8 as f32 * width, y + (dy > 0) as u8 as f32 * width);
            bore_riser(f, wall, (px, py), side, (cut, high), CUT_WIDTH, slabs);
        }
    } }
}

/// The surviving ceiling and the new rock faces inside a roof aperture.
pub(crate) fn bore_roof(f: &Floor, at: (i32, i32), roof: f32, port: gem_core::links::ShaftPort, slabs: &mut Vec<Slab>, pages: &mut Pages) {
    let (x, y) = (at.0 as f32, at.1 as f32);
    let [west, north, east, south] = port.bounds;
    let ends = pages.face(Face { at, side: ROOF, low: 0, high: LUMPS, soil: Soil::Rock });
    for [a, b, u, v] in [[x, y, x + 1., north], [x, south, x + 1., y + 1.], [x, north, west, south], [east, north, x + 1., south]] {
        if a < u && b < v {
            slabs.push(Slab { pos: [a, b, roof, roof], size: [u - a, v - b],
                meta: [CEILING, CEILINGS, 0, CAVE], ends, ..Default::default() });
        }
    }
    for (side, (dx, dy)) in CUT_SIDES.into_iter().enumerate() {
        let (edge, from, to) = match side {
            0 => (west, north, south), 1 => (north, west, east),
            2 => (east, north, south), _ => (south, west, east),
        };
        let grains = ((to - from) / CUT_WIDTH).round() as i32;
        for i in 0..grains {
            let at = from + i as f32 * CUT_WIDTH;
            let (a, b) = if dx != 0 { (edge, at) } else { (at, edge) };
            let (px, py) = (a + (dx + dy.abs()) as f32 * CUT_WIDTH * 0.5, b + (dy + dx.abs()) as f32 * CUT_WIDTH * 0.5);
            let j = f.idx(px, py);
            if f.roof_hole(j) { continue; }
            let low = if f.tiles[j].open() { roof.max(snap(f.ceil_at(px, py))) } else { roof };
            bore_riser(f, (a, b), (px, py), side, (low, port.surface), CUT_WIDTH, slabs);
        }
    }
}

/// Draw from the air side of the cut and take each band's material from the rock behind it.
pub(crate) fn bore_riser(f: &Floor, (x, y): (f32, f32), (px, py): (f32, f32), side: usize, (mut low, high): (f32, f32), width: f32, slabs: &mut Vec<Slab>) {
    use gem_core::tuning::lie::CELLS;
    while low < high {
        let top = (((low * CELLS as f32).floor() + 1.) / CELLS as f32).min(high);
        let of = f.rock_at(px, py, (low + top) * 0.5);
        let ends = crate::masonry::rock_color(of);
        slabs.push(Slab { pos: [x, y, low, low], size: [width, top - low],
            meta: [WALL + side as u8, 0, 0, crate::level::GROUND], ends, ..Default::default() });
        low = top;
    }
}

/// The rock in the neighbouring column, as seen from the lower side of the cut.
/// Use the actual boundary of the excavation for geometry and sample inside the surviving column for the material.
pub(crate) fn bore_side(at: (i32, i32), rock: (i32, i32), side: usize, low: f32, high: [f32; 2], slabs: &mut Vec<Slab>, pages: &mut Pages) {
    let high = high.map(|z| z.max(low));
    let top = high[0].max(high[1]);
    if top <= low { return; }
    let lo = (low * LUMPS as f32 / STEP as f32).floor() as i32 * STEP;
    let hi = (top * LUMPS as f32 / STEP as f32).ceil() as i32 * STEP;
    let ends = pages.face(Face { at: rock, side: (side + 2) % 4, low: lo, high: hi - lo, soil: Soil::Rock });
    slabs.push(Slab { pos: [(at.0 + (side == 2) as i32) as f32, (at.1 + (side == 3) as i32) as f32, low, low],
        size: [1., top - low], meta: [WALL + side as u8, 0, CUT, CAVE],
        lift: lifts(top, [high[0], high[1], top, top]), ends, ..Default::default() });
}

pub struct Caves<'a> { f: &'a Floor, form: &'a Form, any: bool, /// Where the roof has come down.
    gone: &'a dyn Fn(i32, i32) -> bool }
impl<'a> Caves<'a> {
    pub fn of(f: &'a Floor, form: &'a Form, gone: &'a dyn Fn(i32, i32) -> bool) -> Caves<'a> { Caves { f, form, any: !f.is_land() && !f.soil.is_empty(), gone } }
    fn shaft(&self, x: i32, y: i32) -> bool { self.f.roof_hole((y * self.f.w + x) as usize) || (self.gone)(x, y) }
    /// Is this open ground that nobody made?
    pub fn has(&self, x: i32, y: i32) -> bool { self.any && self.f.wild(x, y) }

    /// How high the roof is at a corner. What is built there has the say, and the lowest of it.
    fn roof(&self, x: i32, y: i32) -> f32 {
        let (mut sum, mut n, mut level) = (0., 0., f32::MAX);
        for (a, b) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
            if solid(self.f, a, b) || self.shaft(a, b) { continue; }
            let c = self.f.ceil[(b * self.f.w + a) as usize];
            if self.has(a, b) { (sum, n) = (sum + c, n + 1.); } else { level = level.min(c); }
        }
        snap(if level < f32::MAX { level } else { sum / f32::max(n, 1.) })
    }

    /// The highest the roof comes over a tile. By the middle of it alone its own slope would throw a shadow on itself.
    pub fn top(&self, x: i32, y: i32) -> f32 {
        let tile = (y * self.f.w + x) as usize;
        if self.shaft(x, y) || self.f.shaft_port(tile, true).is_some() { return self.f.ceil[tile]; }
        AT.iter().map(|(p, q)| self.roof(x + p, y + q)).fold(f32::MIN, f32::max) + 0.06
    }

    /// Everything seen from one tile. `lie`: the corners of the ground.
    pub fn build(&self, x: i32, y: i32, biome: u8, stairs: &[crate::stairs::Stair], cracks: &[usize], lie: &dyn Fn(i32, i32) -> [f32; 4], ceil: &dyn Fn(i32, i32) -> f32, cap: Option<&gem_core::breach::BoreRoof>, slabs: &mut Vec<Slab>, pages: &mut Pages) {
        const ROUND_US: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
        let f = self.f;
        let i = (y * f.w + x) as usize;
        let wet = f.tiles[i] == Tile::Water;
        let (fx, fy, g, c) = (x as f32, y as f32, snap(f.ground[i] - if wet { SUNK } else { 0. }), snap(ceil(x, y)));
        let own = lie(x, y);
        let over = |a: i32, b: i32| {
            let tile = (b * f.w + a) as usize;
            if self.has(a, b) && !self.shaft(a, b) && f.shaft_port(tile, true).is_none() {
                AT.map(|(p, q)| self.roof(a + p, b + q))
            } else { [snap(ceil(a, b)); 4] }
        };
        let roof = over(x, y);
        let round = AT.map(|(p, q)| self.form.corner(x + p, y + q));
        let mask = |hit: &dyn Fn(i32, i32) -> bool| ROUND_US.iter().enumerate().fold(0u8, |m, (k, d)| m | (hit(x + d.0, y + d.1) as u8) << k);
        // Water laps at whatever is not water; ground is only dark where rock stands on it.
        let edge = if wet { mask(&|a, b| solid(f, a, b) || f.tiles[(b * f.w + a) as usize] != Tile::Water) } else { mask(&|a, b| solid(f, a, b)) };
        let flat = |pages: &mut Pages, side| pages.face(Face { at: (x, y), side, low: 0, high: LUMPS, soil: Soil::Rock });
        if !f.floor_hole(i) && (cap.is_some() || f.bore_has_pockets(i) || f.shaft_port(i, false).is_some()) {
            bore_floor(f, (x, y), f.bed(i), cap, slabs, pages);
        } else if !f.floor_hole(i) {
            let base = if wet { f.bed(i) } else { g };
            slabs.push(Slab { pos: [fx, fy, g, base], size: [1., 1.], meta: [if wet { WATER } else { FLOOR }, biome, edge, CAVE], lift: lifts(g, own), lean: if wet { Default::default() } else { leans(f, x, y) }, nudge: round.map(|c| c.foot), ends: flat(pages, GROUND), ..Default::default() });
        }
        // Over a roof that is gone the ground draws itself.
        if let Some(port) = f.shaft_port(i, true) {
            bore_roof(f, (x, y), c, port, slabs, pages);
        } else if !self.shaft(x, y) { slabs.push(Slab { pos: [fx, fy, c, c], size: [1., 1.], meta: [CEILING, CEILINGS + biome, mask(&|a, b| solid(f, a, b)), CAVE], lift: lifts(c, roof), nudge: round.map(|c| c.head), ends: flat(pages, ROOF), ..Default::default() }); }
        for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
            let (a, b) = (x + dx, y + dy);
            let ends = EDGES[k].0;
            let (low, high) = (ends.map(|c| own[c]), ends.map(|c| roof[c]));
            let mut face = |low: [f32; 2], high: [f32; 2], by: u8| {
                let from = slabs.len();
                bent(self.form, slabs, (x, y), k, low, high, f.ground[i], [WALL + k as u8, biome, by, CAVE], [0; 2]);
                if slabs.len() == from { return; }
                let (lo, hi) = ((low[0].min(low[1]) * LUMPS as f32 / STEP as f32).floor() as i32 * STEP, (high[0].max(high[1]) * LUMPS as f32 / STEP as f32).ceil() as i32 * STEP);
                let ends = pages.face(Face { at: (a, b), side: (k + 2) % 4, low: lo, high: hi - lo, soil: Soil::Rock });
                for s in slabs[from..].iter_mut().filter(|s| s.meta[3] == CAVE) { s.ends = ends; }
            };
            if crate::cracks::covers(f, cracks, a, b, k) { continue; }
            if stairs.iter().any(|s| s.tile == (a, b) && s.kind == k) {
                face([g + crate::stairs::HIGH; 2], high, 4);
            } else if solid(f, a, b) {
                let (sx, sy) = (dy.abs(), dx.abs());
                // 16 and 32: the rock ends there, and has an edge.
                let ends = |s: i32| !solid(f, x + sx * s, y + sy * s) && !solid(f, a + sx * s, b + sy * s);
                let by = solid(f, x - sx, y - sy) as u8 | (solid(f, x + sx, y + sy) as u8) << 1 | 4 | 8 | (ends(-1) as u8) << 4 | (ends(1) as u8) << 5;
                if let Some(wall) = crate::masonry::bitten(f, a, b) {
                    // The surviving pieces supply the face between the foot and top of the wall.
                    // The cave still supplies any ledge or overhang beyond those pieces.
                    face(low, high.map(|z| z.min(wall.lo)), by | CUT);
                    face(low.map(|z| z.max(wall.hi)), high, by | CUT);
                } else { face(low, high, by); }
            } else {
                let (up, hangs) = (lie(a, b), over(a, b));
                let above = EDGES[k].1.map(|c| up[c]);
                if !f.excavated(i) { face(low, above, 0); }
                if !(self.gone)(x, y) { face([0, 1].map(|n| hangs[EDGES[k].1[n]].min(high[n])), high, 4); }
                if f.excavated(i) && !f.floor_hole((b * f.w + a) as usize) {
                    bore_side((x, y), (a, b), k, f.bed(i), above, slabs, pages);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{level::Level, masonry::RAW};
    use gem_core::{World, bond::TILE};
    use gem_matter::{GRAIN, Stuff};

    #[test]
    fn a_bore_shows_the_exposed_bed_after_reload() {
        let (i, ready) = (0..8).find_map(|seed| {
            let mut w = World::new(seed, gem_core::Delver::ALL[0]).with_breaks();
            let i = w.lab_bore_site()?;
            Some((i, w))
        }).expect("a paved tile above a deeper chamber");
        let mut w = ready.clone();
        assert!(!w.lab_open_ground(i) && w.floor.bed(i) < ready.floor.bed(i));
        let at = (i as i32 % w.floor.w, i as i32 / w.floor.w);
        let (x, y) = (at.0 as f32, at.1 as f32);
        eprintln!("seed {}, bore at {x},{y}", w.seed);
        let mut l = Level::default();
        l.build(&ready.floor);
        let floor = |s: &Slab| s.meta[0] & 15 == FLOOR && s.pos[..2] == [x, y];
        assert!(l.slabs.iter().filter(|s| floor(s)).any(|s| s.program() != crate::level::Program::Cave));
        let saved = World::resume(&w.save_exact()).expect("the cut saves");
        for w in [w, saved] {
            let f = &w.floor;
            assert!(f.excavated(i));
            let bed = f.bed(i);
            let solid = f.stands_at([x + 0.5, y + 0.5, bed - 0.001]).unwrap().0.of;
            let rock = f.rock_face(at.0, at.1, GROUND, 0, LUMPS);
            assert_eq!(rock[(LUMPS / 2 * (LUMPS + 1)) as usize].stuff, solid);
            l.build(f);
            let top = l.slabs.iter().filter(|s| floor(s)).collect::<Vec<_>>();
            assert_eq!(top.len(), 1);
            assert_eq!(top[0].pos[2], bed);
            assert_eq!(top[0].program(), crate::level::Program::Cave);
            let face = Face { at, side: GROUND, low: 0, high: LUMPS, soil: Soil::Rock };
            assert!(l.pages.fields.owns(face), "the exposed bed has its own rock texels");
            assert!(l.slabs.iter().any(|s| (WALL..WALL + 4).contains(&(s.meta[0] & 15)) && s.meta[3] == CAVE
                && s.meta[2] == CUT && (x..=x + 1.).contains(&s.pos[0]) && (y..=y + 1.).contains(&s.pos[1]) && s.pos[2] == bed),
                "the bore's wall comes down to the physical bed");
        }
    }

    #[test]
    fn a_rock_pocket_replaces_its_floor_column_and_draws_the_exposed_sides() {
        let mut w = World::new(0, gem_core::Delver::ALL[0]).with_breaks();
        let tile = w.lab_bore_site().expect("a generated room below this flagstone");
        assert!(!w.lab_open_ground(tile));
        let (x, y) = ((tile % w.floor.w as usize) as f32, (tile / w.floor.w as usize) as f32);
        let (px, py) = (x + 0.34375, y + 0.34375);
        let top = w.floor.bed(tile);
        assert_eq!(w.lab_bore_point(px, py, 0.12), None);
        let saved = World::resume(&w.save_exact()).unwrap();
        let low = saved.floor.bore_bed(px, py).expect("the cut survives reloading");
        let mut level = Level::default();
        level.build(&saved.floor);
        assert_eq!(level.floor_at(px, py), low, "rendered objects follow the saved pocket depth");
        assert_eq!(level.floor_at(px + CUT_WIDTH, py), top, "the cut leaves nearby objects at their original height");
        let ends = |s: &Slab, ax, ay| s.meta[0] & 15 == FLOOR && (s.pos[0]..s.pos[0] + s.size[0]).contains(&ax)
            && (s.pos[1]..s.pos[1] + s.size[1]).contains(&ay);
        assert_eq!(level.slabs.iter().filter(|s| ends(s, px, py)).map(|s| s.pos[2]).collect::<Vec<_>>(), vec![low]);
        assert!(level.slabs.iter().any(|s| ends(s, px + 0.0625, py) && s.pos[2] == top));
        let tops = level.slabs.iter().filter(|s| s.meta[0] & 15 == FLOOR
            && (x..x + 1.).contains(&s.pos[0]) && (y..y + 1.).contains(&s.pos[1])).count();
        assert!(tops <= 5, "a single cut should only subdivide the slabs it touches, found {tops}");
        assert!(level.slabs.iter().any(|s| s.meta[3] == crate::level::GROUND && (WALL..WALL + 4).contains(&(s.meta[0] & 15))
            && (x + 0.25..=x + 0.5).contains(&s.pos[0]) && (y + 0.25..=y + 0.5).contains(&s.pos[1]) && s.pos[2] == low));
    }

    #[test]
    fn a_saved_narrow_shaft_mesh_removes_only_the_open_columns_on_both_floors() {
        let (mut w, tile) = World::lab_fine_bore().expect("a generated shaft above a natural ceiling");
        let (x, y) = ((tile % w.floor.w as usize) as f32 + 0.5, (tile / w.floor.w as usize) as f32 + 0.5);
        assert_eq!(w.lab_bore_point(x, y, 0.15), None);
        let mut w = World::resume(&w.save_exact()).expect("both shaft mouths survive loading");
        let assert_mesh = |floor: &Floor, at: usize, roof: bool| {
            let port = floor.shaft_port(at, roof).expect("a partial aperture");
            let (x, y) = ((at % floor.w as usize) as f32, (at / floor.w as usize) as f32);
            let mut l = Level::default();
            l.build(floor);
            let grid = gem_core::land::BORE_GRID;
            let surface = if roof { CEILING } else { FLOOR };
            for v in 0..grid { for u in 0..grid {
                let (x, y) = (x + (u as f32 + 0.5) * CUT_WIDTH, y + (v as f32 + 0.5) * CUT_WIDTH);
                let covered = l.slabs.iter().any(|s| s.meta[0] & 15 == surface && (s.pos[0]..s.pos[0] + s.size[0]).contains(&x)
                    && (s.pos[1]..s.pos[1] + s.size[1]).contains(&y));
                assert_eq!(covered, !port.contains(x, y), "surface at ({x}, {y}), roof {roof}");
            } }
            let [left, near, right, far] = port.bounds;
            if !roof { assert_eq!(l.floor_at((left + right) * 0.5, (near + far) * 0.5), port.surface); }
            assert!(l.slabs.iter().any(|s| s.meta[3] == crate::level::GROUND && s.meta[0] & 15 == WALL
                && s.pos[0] == left && (near..far).contains(&s.pos[1])
                && if roof { s.pos[2] + s.size[1] == port.surface } else { s.pos[2] == port.surface }),
                "the cut has a rock face down to its physical opening");
        };
        assert_mesh(&w.floor, tile, false);
        let sight = w.sights().into_iter().find(|s| s.down && s.open.iter().any(|([left, top, wide, high], _)| {
            *wide < 1. && *high < 1. && (*left..*left + *wide).contains(&x) && (*top..*top + *high).contains(&y)
        })).expect("the same opening is visible");
        w.place_within(sight.to, |w| {
            let i = w.floor.idx(x + sight.by[0], y + sight.by[1]);
            assert_mesh(&w.floor, i, true);
            // The same exposed roof can use the regular room mesh when there is no cave survey.
            let mut stone = w.floor.clone();
            stone.soil.clear();
            assert_mesh(&stone, i, true);
        }).expect("the opened room is awake");
    }

    #[test]
    fn a_cut_in_a_generated_cave_shows_the_first_stone_left_behind_it() {
        let (mut w, x, y) = World::lab_rock(Stuff::Sandstone).expect("a generated cave with an exposed sandstone face");
        let plane = x as f32;
        assert!(w.floor.wild(x - 1, y));
        let f = &w.floor;
        let view = ((y * f.w) + x - 1) as usize;
        let (lo, hi) = ((f.ground[view] + 0.6) / GRAIN, (f.ceil[view] - 0.4) / GRAIN);
        let at = (lo.ceil() as i32..hi.floor() as i32).find_map(|z| {
            (2..TILE - 2).find_map(|u| {
                let xy = [y as f32 + (u as f32 + 0.5) * GRAIN, (z as f32 + 0.5) * GRAIN];
                let p = [plane + 0.5 * GRAIN, xy[0], xy[1]];
                let front = f.stands_at(p)?.0;
                let back = f.stands_at([front.to[0] + GRAIN * 0.5, xy[0], xy[1]])?.0;
                (!front.id.ground() && front.id != back.id && front.to[0] < plane + 1. - GRAIN).then_some(p)
            })
        }).expect("there is a facing block with another behind it");
        let covers = |s: &Slab, at_x: f32, material: u8| {
            s.meta[0] & 15 == WALL + 2 && s.meta[3] == material && (s.pos[0] - at_x).abs() < 1e-4
                && (s.pos[1]..s.pos[1] + s.size[0]).contains(&at[1])
                && (s.pos[2]..s.pos[2] + s.size[1]).contains(&at[2])
        };
        let mut l = Level::default();
        l.build(f);
        assert!(l.slabs.iter().any(|s| covers(s, plane, CAVE) && s.meta[2] & CUT == 0),
            "the intact cave front covers the chosen stone at {at:?}");

        w.lab_block_out(at);
        for _ in 0..30 {
            w.step(&Default::default());
            if w.floor.stands_at(at).is_none() { break; }
        }
        let f = &w.floor;
        assert!(f.stands_at(at).is_none() && !f.tile(plane + 0.5, at[1]).open(), "only part of the cave face comes out");
        let depth = (1..TILE).find(|&d| f.stands_at([plane + (d as f32 + 0.5) * GRAIN, at[1], at[2]]).is_some()).expect("material remains behind the cut");
        assert!(l.build(f).1);
        assert!(!l.slabs.iter().any(|s| covers(s, plane, CAVE)), "the intact cave front covers the cut at {at:?}");
        assert!(l.slabs.iter().any(|s| covers(s, plane + depth as f32 * GRAIN, RAW)), "the first solid stone behind {at:?} is visible");

        // Leave a ledge below the cut so the cave and surviving grains share one face.
        let wall = crate::masonry::bitten(f, x, y).unwrap();
        let form = Form::of(f).upright(&[(x, y)]).laid(f, |a, b, side| f.walled(a, b, side));
        let cave = Caves::of(f, &form, &|_, _| false);
        let mut slabs = vec![];
        cave.build(x - 1, y, 0, &[], &[], &|_, _| [wall.lo - 0.25; 4],
            &|a, b| f.ceil[(b * f.w + a) as usize], None, &mut slabs, &mut l.pages);
        let lip = slabs.iter().find(|s| s.meta[3] == CAVE && s.meta[0] & 15 == WALL + 2 && s.pos[0] == plane
            && s.pos[2] < wall.lo).expect("a cave ledge remains below the cut");
        assert_ne!(lip.meta[2] & CUT, 0, "the ledge must not carry a second, painted cut");
    }
}
