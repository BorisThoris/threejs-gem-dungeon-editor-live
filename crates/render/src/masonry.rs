//! What is left of a wall that has been bitten into, for `level`: every face of every block that has nothing before it, the
//! wall's own look on the outside and broken stone within.

use crate::level::{CEILING, CEILINGS, FLOOR, Slab, WALL, both, solid};
use gem_core::building::SIDES;
use gem_core::map::Floor;
use gem_core::masonry::{BLOCK, Wall};

/// Marks a face that was inside until somebody broke it. The other marks are listed in level.wgsl, at `meta_`.
pub(crate) const RAW: u8 = 126;

/// What is left of that tile of wall, if a block is out of it. Until then it is drawn as it always was, blows or no blows.
pub fn bitten(f: &Floor, x: i32, y: i32) -> Option<&Wall> {
    if f.walls.of.is_empty() { return None; }
    f.walls.at(x, y).filter(|w| f.tiles[(y * f.w + x) as usize].open() || w.courses().any(|c| (0..4).any(|j| !w.has(c * 4 + j))))
}

/// `biome`: whose look it has.
pub fn blocks(f: &Floor, w: &Wall, biome: u8, slabs: &mut Vec<Slab>) {
    let (first, last) = (*w.courses().start(), *w.courses().end());
    let id = |x: i32, y: i32| (y * f.w + x) as usize;
    let open = f.tiles[id(w.x, w.y)].open();
    for j in 0..4usize {
        let (x, y) = (w.x as f32 + (j & 1) as f32 * BLOCK, w.y as f32 + (j >> 1) as f32 * BLOCK);
        let has = |c: usize| w.has(c * 4 + j);
        let mut lies = |kind: u8, layer: u8, z: f32, raw: u8| slabs.push(Slab { pos: [x, y, z, z], size: [BLOCK; 2], meta: [kind, layer, 0, raw], ..Default::default() });
        for c in first..=last {
            let (low, high) = w.span(c);
            if has(c) {
                if c > first && !has(c - 1) { lies(CEILING, CEILINGS + biome, low, RAW); }
                if c < last && !has(c + 1) { lies(FLOOR, biome, high, RAW); }
            } else {
                if c == first && !open { lies(FLOOR, biome, low, RAW); }
                if c == last { lies(CEILING, CEILINGS + biome, high, RAW); }
            }
        }
        for (d, s) in SIDES.into_iter().enumerate() {
            let out = if s.0 != 0 { (j & 1 == 1) == (s.0 > 0) } else { (j >> 1 == 1) == (s.1 > 0) };
            let across = j ^ if s.0 != 0 { 1 } else { 2 };
            let (a, b) = (w.x + s.0, w.y + s.1);
            // The plane between it and what is beside it, and the way along that.
            let at = [x + (s.0 > 0) as u8 as f32 * BLOCK, y + (s.1 > 0) as u8 as f32 * BLOCK];
            // On the outside it goes by the ground before it, as `level` has it for a wall that is whole.
            let (layer, mix) = if solid(f, a, b) { (biome, [0; 4]) } else { let (two, m) = f.border(id(a, b)); let (p, q) = [(0, 2), (0, 1), (1, 3), (2, 3)][d]; (both(two, 0), [m[p], m[q], m[p], m[q]]) };
            let mut face = |kind: usize, from: f32, to: f32, base: f32, by: u8, raw: u8| if to > from + 0.005 {
                let (layer, ends) = if raw == 0 { (layer, mix) } else { (biome, [0; 4]) };
                slabs.push(Slab { pos: [at[0], at[1], from, base], size: [BLOCK, to - from], meta: [WALL + kind as u8, layer, by, raw], ends, ..Default::default() });
            };
            let beside = if out { bitten(f, a, b) } else { Some(w) };
            if let Some(o) = beside {
                for c in (first..=last).filter(|c| has(*c) && !o.has(c * 4 + across)) { let (low, high) = w.span(c); face(d, low, high, w.lo, 0, RAW); }
                continue;
            }
            if solid(f, a, b) {
                // The end of the wall that nobody has touched.
                for c in (first..=last).filter(|c| !has(*c)) { let (low, high) = w.span(c); face((d + 2) % 4, low, high, w.lo, 0, RAW); }
                continue;
            }
            let (ground, ceil) = (f.ground[id(a, b)], f.ceil[id(a, b)]);
            // What stands next to each other in one piece, as far as it can be seen from there: as the wall was.
            let half = if s.0 != 0 { j >> 1 } else { j & 1 };
            let (sx, sy) = (s.1.abs(), s.0.abs());
            let turns = if half == 0 { solid(f, a - sx, b - sy) as u8 } else { (solid(f, a + sx, b + sy) as u8) << 1 };
            let mut c = first;
            while c <= last {
                let (low, high) = w.span(c);
                if !has(c) {
                    // From in there: the floor and the roof outside have an edge.
                    face((d + 2) % 4, low, high.min(ground), w.lo, 0, RAW);
                    face((d + 2) % 4, low.max(ceil), high, w.lo, 0, RAW);
                    c += 1;
                    continue;
                }
                while c < last && has(c + 1) { c += 1; }
                let (from, to) = (low.max(ground), w.span(c).1.min(ceil));
                face(d, from, to, ground, turns | ((to >= ceil - 0.01) as u8) << 2 | ((from <= ground + 0.01) as u8) << 3, 0);
                c += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::level::Level;
    use gem_core::{World, map::Biome};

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
        assert!(super::RAW == 126 && include_str!("shaders/level.wgsl").contains("meta_.w == 126u"), "127 is taken, and the shader asks for this very number");
        let t = l.texels[8 * crate::level::MAP + 7];
        assert!(t[0] == 0 && t[2] > 0 && t[1] > 0, "one can look through it, over a sill: {t:?}");
        // And where heights are written wide, because there is a hall on the floor: the sill for ground, the edge above for ceiling.
        let far = w.floor.idx(3.5, 3.5);
        w.floor.ceil[far] = 9.;
        let (from, to) = w.floor.walls.at(7, 8).unwrap().hole().unwrap();
        let mut l = Level::default();
        l.build(&w.floor);
        l.update(&w.floor);
        let (t, h) = (l.texels[8 * crate::level::MAP + 7], l.highs[8 * 2 * crate::level::MAP + 7]);
        let read = |a: u8, b: u8| u16::from_be_bytes([a, b]) as f32 / 256. - 64.;
        assert!((read(h[0], h[1]) - from).abs() < 0.01 && (read(h[2], h[3]) - to).abs() < 0.01, "{h:?} for {from} to {to}");
        assert!(t[0] == 0 && t[3] as f32 / 8. - 2. >= from && t[2] & 64 == 0, "{t:?}");
    }
}
