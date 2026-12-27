//! What is left of a wall that has been bitten into, for `level`: every face of every block that has nothing before it, the
//! wall's own look on the outside and broken stone within.

use crate::level::{CEILING, CEILINGS, FLOOR, Slab, WALL, both, solid};
use gem_core::bond::{Flat, TILE, axis, without};
use gem_core::building::SIDES;
use gem_core::looks::built_of;
use gem_core::map::Floor;
use gem_core::masonry::{Into, Wall};
use gem_matter::{GRAIN, Stuff};

/// Marks a face that was inside until somebody broke it. The other marks are listed in level.wgsl, at `meta_`.
pub(crate) const RAW: u8 = 126;
/// A face of the cut hillside takes the light with the rest of the land.
const CUT_ROCK: u8 = 241;

fn behind(s: &Slab) -> [f32; 3] {
    let mut at = [s.pos[0], s.pos[1], s.pos[2]];
    let half = GRAIN * 0.5;
    match s.meta[0] & 15 {
        FLOOR | CEILING => {
            at[0] += s.size[0] * 0.5;
            at[1] += s.size[1] * 0.5;
            at[2] += if s.meta[0] & 15 == FLOOR { -half } else { half };
        }
        wall => {
            let (dx, dy) = SIDES[(wall - WALL) as usize];
            at[0] += dy.abs() as f32 * s.size[0] * 0.5 - dx as f32 * half;
            at[1] += dx.abs() as f32 * s.size[0] * 0.5 - dy as f32 * half;
            at[2] += s.size[1] * 0.5;
        }
    }
    at
}

pub(crate) fn rock_color(of: Stuff) -> [u8; 4] {
    use gem_core::{layers::Bed, sod::Is};
    let bed = Bed::ALL.into_iter().find(|bed| bed.stuff() == of).unwrap_or(Bed::Granite);
    let [r, g, b] = crate::fields::hue(Is::Rock(bed, of), 0., 0.5).map(crate::fields::byte);
    [r, g, b, 0]
}

/// What is left of that tile of wall, if a block is out of it. Until then it is drawn as it always was, blows or no blows.
pub fn bitten(f: &Floor, x: i32, y: i32) -> Option<&Wall> {
    if f.walls.of.is_empty() { return None; }
    f.walls.at(x, y).filter(|w| f.tiles[(y * f.w + x) as usize].open() || f.walls.bitten(w))
}
/// Tells every face that was inside a wall at which sides of its tile that wall had one that was dressed. From there the shader counts
/// how many grains in a place lies, and what lies so deep is on the pages of `gem_matter::lay`.
pub fn strata(f: &Floor, slabs: &mut [Slab]) {
    for s in slabs.iter_mut().filter(|s| s.meta[3] == RAW) {
        // The tile the stone is in, not the one before it.
        let (kind, half) = (s.meta[0] & 15, s.size[0] / 2.);
        let (x, y) = if (WALL..WALL + 4).contains(&kind) { let o = SIDES[(kind - WALL) as usize]; (s.pos[0] - o.0 as f32 * 0.02 + half * o.1.abs() as f32, s.pos[1] - o.1 as f32 * 0.02 + half * o.0.abs() as f32) } else { (s.pos[0] + half, s.pos[1] + s.size[1] / 2.) };
        s.meta[1] = (s.meta[1] & 15) % CEILINGS | f.dressed(x.floor() as i32, y.floor() as i32) << 4;
        s.ends = [0; 4];
    }
}
const UP: usize = 4;
const DOWN: usize = 5;
/// The side of a box that looks that way.
fn side(from: [i32; 3], to: [i32; 3], d: usize) -> Flat { let ((k, on), mut a, mut b) = (axis(d), from, to); let at = if on { to[k] } else { from[k] }; (a[k], b[k]) = (at, at); (a, b) }
/// What of a flat piece none of those boxes lies against on that side of it.
fn bare(face: Flat, by: &[Flat], d: usize) -> Vec<Flat> {
    let (k, on) = axis(d);
    let at = face.0[k];
    by.iter().filter(|b| if on { b.0[k] <= at && b.1[k] > at } else { b.0[k] < at && b.1[k] >= at }).fold(vec![face], |all, b| all.into_iter().flat_map(|l| without(l, *b, k)).collect())
}

/// A cap cut from above shows the tops, undersides and exposed grain edges of what is left.
/// Once a cut reaches the bearers, draw them together with the cap so their shared faces stay hidden.
pub(crate) fn roof_cap(f: &Floor, (x, y): (i32, i32), cap: Option<&[[i32; 3]]>, detached: Option<&[[i32; 3]]>, slabs: &mut Vec<Slab>) {
    let i = (y * f.w + x) as usize;
    let roof = f.roof_was(i);
    let shaped = f.cap_shaped(i);
    let cuts = cap.unwrap_or(&[]);
    let bearers = shaped || detached.is_some() || cuts.iter().any(|p| p[2] < 0);
    // A paged cap still covers the old top of its bearers. With no cap, the tops of the stubs are exposed.
    let paged_cap = cap.is_none() && f.ceil[i] == roof && !f.roof_hole(i) && !f.beds.open(x, y);
    let lo = [x * TILE, y * TILE, if bearers { i32::MIN } else { 0 }];
    let hi = [lo[0] + TILE, lo[1] + TILE, if cap.is_some() { i32::MAX } else { 0 }];
    let to_grains = |mut p: [f32; 3]| { p[2] -= roof; p.map(|a| (a / GRAIN).round() as i32) };
    let mut pieces = f.roof_pieces(x, y);
    if bearers { pieces.sort_by(|a, b| a.from[2].total_cmp(&b.from[2]).then(a.id.cmp(&b.id))); }
    let (whole, materials): (Vec<Flat>, Vec<_>) = pieces.into_iter().map(|p| {
        let look = if p.of == Stuff::Iron { gem_matter::lay::IRON } else { built_of(p.of) as usize };
        ((to_grains(p.from), to_grains(p.to)), look as u8)
    }).unzip();
    let within = |&(a, b): &Flat| {
        let a = [0, 1, 2].map(|k| a[k].max(lo[k]));
        let b = [0, 1, 2].map(|k| b[k].min(hi[k]));
        (0..3).all(|k| a[k] < b[k]).then_some((a, b))
    };
    let (own, own_materials): (Vec<_>, Vec<_>) = whole.iter().zip(&materials)
        .filter_map(|(bounds, &look)| within(bounds).map(|p| (p, look))).unzip();
    let neighbours = SIDES.map(|(dx, dy)| {
        let (a, b) = (x + dx, y + dy);
        if !shaped || !f.inside(a, b) { return Vec::new(); }
        if solid(f, a, b) && bitten(f, a, b).is_none() {
            let top = to_grains([0., 0., f.ceil[(b * f.w + a) as usize]])[2];
            return vec![([a * TILE, b * TILE, i32::MIN], [(a + 1) * TILE, (b + 1) * TILE, top])];
        }
        f.roof_pieces(a, b).into_iter().map(|p| (to_grains(p.from), to_grains(p.to))).collect()
    });
    let g = |a| a as f32 * GRAIN;
    let mut put = |(a, b): Flat, d, look| {
        let z = roof + g(a[2]);
        let k = axis(d).0;
        let (kind, layer, size) = match d {
            UP => (FLOOR, look, [g(b[0] - a[0]), g(b[1] - a[1])]),
            DOWN => (CEILING, look + CEILINGS, [g(b[0] - a[0]), g(b[1] - a[1])]),
            _ => (WALL + d as u8, look, [g(b[1 - k] - a[1 - k]), g(b[2] - a[2])]),
        };
        slabs.push(Slab { pos: [g(a[0]), g(a[1]), z, roof], size, meta: [kind, layer, 0, RAW], ..Default::default() });
    };
    for (index, (bounds, look)) in own.iter().zip(own_materials).enumerate() {
        for d in 0..=DOWN {
            let face = side(bounds.0, bounds.1, d);
            let (k, on) = axis(d);
            let boundary = k < 2 && face.0[k] == if on { hi[k] } else { lo[k] };
            if boundary && !shaped { continue; }
            if paged_cap && d == UP && face.0[2] == 0 { continue; }
            let mut exposed = bare(face, &own, d);
            if boundary {
                exposed = exposed.into_iter().flat_map(|l| bare(l, &neighbours[d], d)).collect();
            }
            if bearers {
                // Where a joist meets a deeper beam, reuse the beam's coincident face.
                for &cover in own[..index].iter().filter(|(a, b)| (if on { b[k] } else { a[k] }) == face.0[k]) {
                    exposed = exposed.into_iter().flat_map(|l| without(l, cover, k)).collect();
                }
            }
            for exposed in exposed { put(exposed, d, look); }
        }
    }
    if shaped { return; }
    // A cut on a tile edge can expose the end of a bearer whose surviving part lies on the other tile.
    let mut rim = |[u, v]: [i32; 2], bottom: i32, top: i32| {
        let at = [u, v];
        for d in 0..4 {
            let (k, on) = axis(d);
            let (edge, along) = (if on { lo[k] } else { hi[k] }, 1 - k);
            if at[k] != edge - (!on) as i32 { continue; }
            for (bounds, &look) in whole.iter().zip(&materials) {
                let (mut a, mut b) = side(bounds.0, bounds.1, d);
                if a[k] != edge { continue; }
                a[along] = a[along].max(at[along]);
                b[along] = b[along].min(at[along] + 1);
                a[2] = a[2].max(bottom);
                b[2] = b[2].min(top);
                if a[along] < b[along] && a[2] < b[2] { for exposed in bare((a, b), &own, d) { put(exposed, d, look); } }
            }
        }
    };
    for &[u, v, bottom] in cuts.iter().filter(|p| p[2] < 0) { rim([u, v], bottom, 0); }
    for &[u, v, mask] in detached.unwrap_or_default() {
        let cut = cuts.binary_search_by_key(&(u, v), |p| (p[0], p[1])).map_or(0, |j| cuts[j][2].min(0));
        for bit in 0..6 {
            let top = -bit;
            if mask & (1 << bit) != 0 && top <= cut { rim([u, v], top - 1, top); }
        }
    }
}

/// `biome`: whose look it has.
pub fn blocks(f: &Floor, w: &Wall, biome: u8, slabs: &mut Vec<Slab>) {
    let first = slabs.len();
    let foothill = f.foothill_cut(w.x, w.y);
    let id = |x: i32, y: i32| (y * f.w + x) as usize;
    let g = |v: i32| v as f32 * GRAIN;
    let grains = |h: f32| (h / GRAIN).round() as i32;
    let open = f.tiles[id(w.x, w.y)].open();
    // The part of each stone that is in this tile: the rest of it is drawn with the next.
    let tile = |x: i32, y: i32, lo: i32, hi: i32| ([x * TILE, y * TILE, lo], [x * TILE + TILE, y * TILE + TILE, hi]);
    let all = tile(w.x, w.y, grains(w.lo), grains(w.hi));
    let within = |w: &Wall| -> Vec<Flat> { let t = tile(w.x, w.y, i32::MIN, i32::MAX); f.walls.left(w).filter(|b| !b.is_coping()).flat_map(|b: &Into| f.walls.grain_sections(([0, 1, 2].map(|k| (b.from[k] as i32).max(t.0[k])), [0, 1, 2].map(|k| (b.to[k] as i32).min(t.1[k]))))).collect() };
    let own = within(w);
    let lies = |(a, b): Flat, up: bool, slabs: &mut Vec<Slab>| { let (kind, layer, z) = if up { (FLOOR, biome, g(a[2])) } else { (CEILING, CEILINGS + biome, g(a[2])) }; slabs.push(Slab { pos: [g(a[0]), g(a[1]), z, z], size: [g(b[0] - a[0]), g(b[1] - a[1])], meta: [kind, layer, 0, RAW], ..Default::default() }); };
    for b in &own {
        if f.is_land() && !foothill || b.1[2] < all.1[2] {
            for l in bare(side(b.0, b.1, UP), &own, UP) { lies(l, true, slabs); }
        }
        if b.0[2] > all.0[2] { for l in bare(side(b.0, b.1, DOWN), &own, DOWN) { lies(l, false, slabs); } }
    }
    // Where they are gone at the bottom and at the top.
    if !open { for l in bare(side(all.0, all.1, DOWN), &own, UP) { lies(l, true, slabs); } }
    if !f.is_land() { for l in bare(side(all.0, all.1, UP), &own, DOWN) { lies(l, false, slabs); } }
    for (d, s) in SIDES.into_iter().enumerate() {
        let ((k, on), (a, b)) = (axis(d), (w.x + s.0, w.y + s.1));
        let edge = side(all.0, all.1, d);
        // Outside, the wall's own material stays visible when it breaks. The dungeon can have a facing on each side.
        let (layer, mix) = if f.is_land() || solid(f, a, b) { (biome, [0; 4]) } else { let (two, m) = f.border(id(a, b)); let (p, q) = [(0, 2), (0, 1), (1, 3), (2, 3)][d]; (both(two, 0), [m[p], m[q], m[p], m[q]]) };
        let mut face = |kind: usize, l: Flat, base: f32, by: u8, raw: u8| if l.1[2] > l.0[2] {
            let (layer, ends) = if raw == 0 { (layer, mix) } else { (biome, [0; 4]) };
            slabs.push(Slab { pos: [g(l.0[0]), g(l.0[1]), g(l.0[2]), base], size: [g(l.1[1 - k] - l.0[1 - k]), g(l.1[2] - l.0[2])], meta: [WALL + kind as u8, layer, by, raw], ends, ..Default::default() });
        };
        // Inside the tile: whatever nothing lies against.
        for o in own.iter().filter(|o| side(o.0, o.1, d).0[k] != edge.0[k]) { for l in bare(side(o.0, o.1, d), &own, d) { face(d, l, w.lo, 0, RAW); } }
        let at_edge = |all: &[Flat]| all.iter().filter(|o| if on { o.1[k] == edge.0[k] } else { o.0[k] == edge.0[k] }).copied().collect::<Vec<_>>();
        if let Some(o) = bitten(f, a, b) {
            let over = within(o);
            for l in at_edge(&own) { for l in bare(side(l.0, l.1, d), &over, d) { face(d, l, w.lo, 0, RAW); } }
            continue;
        }
        let gone = bare(edge, &own, (d + 2) % 4);
        if solid(f, a, b) {
            // The end of the wall that nobody has touched.
            for l in gone { face((d + 2) % 4, l, w.lo, 0, RAW); }
            continue;
        }
        let ground = if foothill { w.lo } else { f.ground[id(a, b)] };
        let ceil = f.ceil[id(a, b)];
        let between = |l: Flat, lo: i32, hi: i32| { let (mut a, mut b) = l; (a[2], b[2]) = (a[2].max(lo), b[2].min(hi)); (a, b) };
        for l in &gone {
            // From in there: the floor and the roof outside have an edge.
            face((d + 2) % 4, between(*l, i32::MIN, grains(ground)), w.lo, 0, RAW);
            face((d + 2) % 4, between(*l, grains(ceil), i32::MAX), w.lo, 0, RAW);
        }
        // The rest in as few pieces as may be, for it is as the wall was.
        let (sx, sy) = (s.1.abs(), s.0.abs());
        for l in gone.iter().fold(vec![between(edge, grains(ground), grains(ceil))], |all, h| all.into_iter().flat_map(|l| without(l, *h, k)).collect()) {
            let at = |v: i32| if v == edge.0[1 - k] { solid(f, a - sx, b - sy) as u8 } else { 0 } | if v == edge.1[1 - k] { (solid(f, a + sx, b + sy) as u8) << 1 } else { 0 };
            let (from, to) = (g(l.0[2]), g(l.1[2]));
            face(d, l, ground, at(l.0[1 - k]) | at(l.1[1 - k]) | ((to >= ceil - 0.03) as u8) << 2 | ((from <= ground + 0.03) as u8) << 3, 0);
        }
    }
    if foothill {
        let stand = f.stands_in(all.0.map(g), all.1.map(g), false);
        for slab in &mut slabs[first..] {
            let at = behind(slab);
            let of = stand.pieces.iter().find(|p| p.kind == gem_core::pieces::Kind::Rock
                && (0..3).all(|k| (p.from[k]..p.to[k]).contains(&at[k])))
                .map_or_else(|| f.rock_at(at[0], at[1], at[2]), |p| p.of);
            slab.meta[3] = CUT_ROCK;
            slab.ends = rock_color(of);
        }
    } else {
        let backing: Vec<_> = f.walls.left(w).filter_map(|b| Some((b, f.walls.backing_stuff(b)?))).collect();
        if !backing.is_empty() {
            for slab in slabs[first..].iter_mut().filter(|s| s.meta[3] == RAW) {
                let at = behind(slab);
                if let Some((_, of)) = backing.iter().find(|(b, _)| (0..3).all(|k| (g(b.from[k] as i32)..g(b.to[k] as i32)).contains(&at[k]))) {
                    slab.meta[3] = crate::level::GROUND;
                    slab.ends = rock_color(*of);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::level::{Level, WALL};

    #[test]
    fn generated_tears_draw_each_bed_that_stands_behind_them() {
        use super::Stuff::{self, Coal, Granite, Slate};
        for (seed, depth, x, y, expect) in [(2, 3, 49., 18., &[Granite][..]), (7, 2, 84., 97., &[Slate, Coal][..])] {
            let w = gem_core::World::lab_on(gem_core::map::Floor::generate(seed, depth, Default::default()));
            let f = &w.floor;
            let mut l = Level::default();
            l.build(f);
            let mut found = [false; Stuff::ALL.len()];
            for s in l.slabs.iter().filter(|s| s.meta[0] == WALL + 3 && s.meta[3] == crate::level::GROUND) {
                let at = super::behind(s);
                if !(x..x + 1.).contains(&at[0]) || !(y..y + 1.).contains(&at[1]) { continue; }
                let air = [at[0], at[1] - super::GRAIN, at[2]];
                assert!(f.stands_at(air).is_none());
                let of = f.stands_at(at).unwrap().0.of;
                assert_eq!(s.ends, super::rock_color(of));
                found[of as usize] = true;
            }
            assert!(expect.iter().all(|&of| found[of as usize]), "seed {seed}: the native backing draws through the opening");
        }
    }

    #[test]
    fn a_generated_tear_draws_the_surviving_wall_behind_the_air() {
        use gem_core::map::Floor;
        use gem_core::World;
        let mut found = 0;
        for (seed, depth) in [(1, 1), (2, 3)] {
            let w = World::lab_on(Floor::generate(seed, depth, Default::default()));
            let f = &w.floor;
            let mut l = Level::default();
            l.build(f);
            for t in gem_core::form::torn(f) {
                let (dx, dy) = gem_core::building::SIDES[t.side];
                let (x, y) = (t.x - dx, t.y - dy);
                if !f.inside(x, y) || super::bitten(f, x, y).is_none() { continue; }
                let interior = |p: [f32; 3]| (p[0].floor() as i32, p[1].floor() as i32) == (x, y);
                let recess = l.slabs.iter().filter(|s| s.meta[0] & 15 == WALL + t.side as u8 && s.meta[3] == super::RAW).any(|s| {
                    let in_wall = super::behind(s);
                    let in_air = [in_wall[0] + dx as f32 * gem_matter::GRAIN, in_wall[1] + dy as f32 * gem_matter::GRAIN, in_wall[2]];
                    interior(in_air) && f.stands_at(in_air).is_none() && f.stands_at(in_wall).is_some()
                });
                if recess { found += 1; }
            }
        }
        assert!(found > 0);
    }
    use gem_core::{World, map::Biome};

    #[test]
    fn courtyard_faces_show_the_generated_stonework() {
        let w = World::lab_land(gem_core::land::LAND);
        let mut l = Level::default();
        l.pages.most = crate::pages::TALL;
        l.build(&w.floor);
        let (left, north, width, _) = gem_core::land::YARD;
        let mut faces = Vec::new();
        for y in north..north + 3 { for x in left..left + width {
            if w.floor.walled(x, y, 1) { faces.push((x, y)); }
        } }
        assert!(!faces.is_empty(), "the towers have exposed faces on the courtyard side");
        assert!(faces.into_iter().any(|(x, y)| {
            let Some(page) = l.pages.wall_face(x, y, 1) else { return false };
            l.slabs.iter().any(|s| s.pos[..2] == [x as f32, y as f32] && s.pos[3] == page.code())
        }), "the visible stones use a generated wall page");
    }

    #[test]
    fn a_resting_courtyard_dent_draws_the_stone_behind_the_missing_grains() {
        use gem_core::{bond::{TILE, axis}, building::SIDES, map::Tile};
        use gem_matter::GRAIN;

        let w = World::above(gem_core::land::LAND, gem_core::Delver::ALL[0]);
        let f = &w.floor;
        let (tile, side, surface, back) = f.walls.of.iter().filter(|wall| f.walls.bitten(wall)).find_map(|wall| {
            let tile = [wall.x, wall.y];
            SIDES.into_iter().enumerate().find_map(|(side, (dx, dy))| {
                let front = (wall.x + dx, wall.y + dy);
                if f.tiles[(front.1 * f.w + front.0) as usize] != Tile::Floor { return None; }
                let (across, outward) = axis(side);
                let along = 1 - across;
                let plane = (tile[across] + i32::from(outward)) as f32;
                let inward = if outward { -1. } else { 1. };
                let low = (wall.lo / GRAIN).round() as i32;
                let high = (wall.hi / GRAIN).round() as i32;
                for z in low + 1..high - 1 { for grain in 1..TILE - 1 {
                    let mut surface = [0., 0., (z as f32 + 0.5) * GRAIN];
                    surface[across] = plane;
                    surface[along] = tile[along] as f32 + (grain as f32 + 0.5) * GRAIN;
                    let inside = |depth: f32| { let mut p = surface; p[across] += inward * depth * GRAIN; p };
                    let tip = inside(0.5);
                    let grain = tip.map(|p| (p / GRAIN).floor() as i32);
                    let in_block = f.walls.left(wall).any(|b| (0..3).all(|k| (i32::from(b.from[k])..i32::from(b.to[k])).contains(&grain[k])));
                    if !in_block || f.stands_at(tip).is_some() { continue; }
                    if let Some(depth) = (1..=4).find(|&d| f.stands_at(inside(d as f32 + 0.5)).is_some()) {
                        return Some((tile, side, surface, inside(depth as f32)[across]));
                    }
                } }
                None
            })
        }).expect("the generated wall has a recess backed by stone");

        let saved = World::resume(&w.save_exact()).expect("the generated recess can be saved");
        for world in [&w, &saved] {
            let f = &world.floor;
            let mut l = Level::default();
            l.pages.most = crate::pages::TALL;
            l.build(f);
            let (across, _) = axis(side);
            let along = 1 - across;
            let check = |l: &Level| {
                let at = |s: &&crate::level::Slab, plane: f32| {
                    s.meta[0] & 15 == WALL + side as u8 && (s.pos[across] - plane).abs() < 1e-4
                        && (s.pos[along]..s.pos[along] + s.size[0]).contains(&surface[along])
                        && (s.pos[2]..s.pos[2] + s.size[1]).contains(&surface[2])
                };
                assert!(!l.slabs.iter().any(|s| at(&s, surface[across])), "a facade covers the recess at {surface:?}");
                assert!(l.slabs.iter().filter(|s| at(s, back)).any(|s| s.meta[3] == super::RAW), "no exposed stone at {back} behind {surface:?}");
            };
            check(&l);
            while !l.pages.fill(f, [world.player.x, world.player.y], 128) {}
            l.build(f);
            check(&l);
            l.update(f);
            assert_eq!(l.texels[tile[1] as usize * crate::level::MAP + tile[0] as usize][0], 255, "the wall still occludes light");
        }
    }

    #[test]
    fn a_foothill_recess_shows_the_rock_that_the_pick_leaves() {
        use crate::level::Program;
        use gem_core::land::{SKY, Soil, Spot};
        use gem_core::map::Tile;
        use gem_matter::breaks::Breaks;
        use super::{CUT_ROCK, GRAIN, SIDES, behind, rock_color};

        let (w, x, y, side) = [gem_core::land::LAND, 5, 13, 34, 89].into_iter().find_map(|seed| {
            let mut w = World::above_with(seed, gem_core::Delver::ALL[0], 7);
            let f = &w.floor;
            let reached = f.steps(f.start);
            let sides = |x, y| SIDES.into_iter().enumerate().filter_map(move |(side, (dx, dy))| {
                let i = (y * f.w + x) as usize;
                let j = ((y + dy) * f.w + x + dx) as usize;
                if f.tiles[i] != Tile::Wall || f.soil[i] != Soil::Rock || f.tiles[j] != Tile::Floor
                    || f.room_at[j] != Spot::Cave as i16 || f.ceil[j] >= SKY { return None; }
                let at = (x as f32 + 0.5 + dx as f32, y as f32 + 0.5 + dy as f32);
                let z = f.ground_at(at.0, at.1) + gem_core::tuning::EYE_H - 0.1;
                let of = f.rock_at(x as f32 + 0.5 + dx as f32 * 0.45, y as f32 + 0.5 + dy as f32 * 0.45, z);
                matches!(of.breaks(), Breaks::Blocks | Breaks::Shatters).then_some((side, at, j))
            });
            let mut faces = Vec::new();
            for y in 1..f.h - 1 { for x in 1..f.w - 1 {
                faces.extend(sides(x, y).filter(|(_, _, j)| reached[*j] < u16::MAX).map(|(side, at, _)| (x, y, side, at)));
            } }
            for (x, y, side, at) in faces {
                w.lab_stand(at.0, at.1);
                w.lab_pick();
                let on = (x as f32 + 0.5, y as f32 + 0.5);
                for _ in 0..3 {
                    w.lab_strikes(at, on, 0., false);
                    if w.floor.foothill_cut(x, y) && super::bitten(&w.floor, x, y).is_some() { return Some((w, x, y, side)); }
                }
            }
            None
        }).expect("a pick can reach brittle rock in a generated foothill gallery");

        let (dx, dy) = SIDES[side];
        let (across, sign) = if dx == 0 { (1, dy) } else { (0, dx) };
        let tile = [x, y];
        let plane = (tile[across] + (sign > 0) as i32) as f32;
        let saved = World::resume(&w.save_exact()).expect("the carved foothill survives exact reload");
        for world in [&w, &saved] {
            let f = &world.floor;
            let mut level = Level::default();
            level.build(f);
            let cuts = level.slabs.iter().filter(|s| {
                if s.meta[3] != CUT_ROCK || s.meta[0] & 15 != WALL + side as u8 { return false; }
                let mid = behind(s);
                (0..2).all(|k| mid[k].floor() as i32 == tile[k])
                    && (plane - s.pos[across]) * sign as f32 > GRAIN * 0.5
            }).collect::<Vec<_>>();
            assert!(!cuts.is_empty(), "seed {}, rock at {tile:?} has a recessed face on side {side}", world.seed);
            for slab in cuts {
                let at = behind(slab);
                let piece = f.stands_at(at).expect("a visible cut is backed by standing rock").0;
                assert_eq!(piece.kind, gem_core::pieces::Kind::Rock);
                assert_eq!(slab.program(), Program::Land);
                assert_eq!(slab.ends, rock_color(piece.of), "the face at {at:?} uses the rock that stands there");
            }
        }
    }

    #[test]
    fn a_yard_wall_shows_the_blocks_left_after_a_blast() {
        let mut w = World::lab_land(gem_core::land::LAND);
        let mut l = Level::default();
        l.build(&w.floor);
        let at = (47., 48.);
        let here = |s: &&crate::level::Slab| (at.0..=at.0 + 1.).contains(&s.pos[0]) && (at.1..at.1 + 1.).contains(&s.pos[1]);
        assert!(!l.slabs.iter().filter(here).any(|s| s.meta[3] == super::RAW));
        w.lab_bomb(48.3, 48.5);
        for _ in 0..60 { w.step(&Default::default()); }
        assert!(super::bitten(&w.floor, 47, 48).is_some());
        assert!(l.build(&w.floor).1);
        assert!(l.slabs.iter().filter(here).any(|s| s.meta[3] == super::RAW));
    }

    #[test]
    fn a_damaged_timber_jamb_keeps_its_own_wall_finish() {
        let mut w = World::lab_land(0);
        let (x, y) = (59, 57);
        let i = (y * w.floor.w + x) as usize;
        assert_eq!(w.floor.built_at(i), Biome::Timber);
        let low = w.floor.ground[i];
        w.lab_blocks_out(x, y, low + 0.8, low + 1.1);
        for _ in 0..40 { w.step(&Default::default()); }
        let wall = super::bitten(&w.floor, x, y).expect("the generated jamb has lost blocks");
        let mut slabs = vec![];
        super::blocks(&w.floor, wall, Biome::Timber as u8, &mut slabs);
        let faces: Vec<_> = slabs.iter().filter(|s| (WALL..WALL + 4).contains(&(s.meta[0] & 15)) && s.meta[3] == 0).collect();
        assert!(!faces.is_empty(), "some exterior faces remain");
        assert!(faces.iter().all(|s| s.meta[1] == Biome::Timber as u8 && s.ends == [0; 4]),
            "the wall's timber carries across every remaining exterior face");
    }

    #[test]
    fn the_wall_top_draws_only_the_coping_that_is_left() {
        let mut w = World::lab_land(gem_core::land::LAND);
        let mut l = Level::default();
        let (x, y) = (47, 48);
        let cap = w.floor.coping(x, y).unwrap();
        let (a, b) = (0..4).flat_map(|b| (0..4).map(move |a| (a, b))).find(|&(a, b)| cap[b][a].is_some_and(|(lo, hi)| hi - lo >= 0.125)).unwrap();
        let (lo, hi) = cap[b][a].unwrap();
        let (x, y) = (x as f32 + a as f32 / 4., y as f32 + b as f32 / 4.);
        let drawn = |l: &Level| l.slabs.iter().any(|s| s.meta[0] == crate::level::FLOOR && s.size == [0.25; 2] && s.pos[..3] == [x, y, hi]);
        l.build(&w.floor);
        assert!(drawn(&l));
        w.lab_block_out([x + 0.125, y + 0.125, (lo + hi) / 2.]);
        for _ in 0..90 { w.step(&Default::default()); }
        assert!(l.build(&w.floor).1);
        assert!(!drawn(&l));
    }

    #[test]
    fn a_wall_with_a_hole_is_drawn_as_blocks_and_lets_light_through() {
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        let mut l = Level::default();
        l.build(&w.floor);
        l.update(&w.floor);
        let whole = l.slabs.len();
        assert!(!l.build(&w.floor).1, "nothing has changed");
        w.lab_blocks_out(7, 8, 0.9, 1.6);
        for _ in 0..40 { w.step(&Default::default()); }
        assert!(l.build(&w.floor).1 && l.update(&w.floor));
        assert!(l.slabs.len() > whole + 8, "{} faces, {whole} before", l.slabs.len());
        let raw: Vec<_> = l.slabs.iter().filter(|s| s.meta[3] == super::RAW).collect();
        assert!(raw.len() > 8 && raw.iter().all(|s| s.program() == crate::level::Program::Built), "{} broken faces", raw.len());
        // And what nobody has touched shows the same stones as before.
        let face: Vec<_> = l.slabs.iter().filter(|s| s.meta[3] == 0 && [WALL, WALL + 1, WALL + 2, WALL + 3].contains(&(s.meta[0] & 15)) && (s.pos[0] == 7. || s.pos[0] == 8.) && s.pos[1] >= 8. && s.pos[1] < 9.).collect();
        assert!(face.len() > 2 && face.iter().all(|s| s.meta[0] & crate::pages::PAGED != 0), "{} of {}", face.iter().filter(|s| s.meta[0] & crate::pages::PAGED != 0).count(), face.len());
        assert!(super::RAW == 126 && include_str!("shaders/level.wgsl").contains("meta_.w == 126u"), "127 is taken, and the shader asks for this very number");
        let t = l.texels[8 * crate::level::MAP + 7];
        assert!(t[0] == 0 && t[2] > 0 && t[1] > 0, "one can look through it, over a sill: {t:?}");
        // And where heights are written wide, because there is a hall on the floor: the sill for ground, the edge above for ceiling.
        let far = w.floor.idx(3.5, 3.5);
        w.floor.ceil[far] = 9.;
        let (from, to) = w.floor.walls.hole(w.floor.walls.at(7, 8).unwrap()).unwrap();
        let mut l = Level::default();
        l.build(&w.floor);
        l.update(&w.floor);
        let (t, h) = (l.texels[8 * crate::level::MAP + 7], l.highs[8 * 2 * crate::level::MAP + 7]);
        let read = |a: u8, b: u8| u16::from_be_bytes([a, b]) as f32 / 256. - 64.;
        assert!((read(h[0], h[1]) - from).abs() < 0.01 && (read(h[2], h[3]) - to).abs() < 0.01, "{h:?} for {from} to {to}");
        assert!(t[0] == 0 && t[3] as f32 / 8. - 2. >= from && t[2] & 64 == 0, "{t:?}");
    }
}
