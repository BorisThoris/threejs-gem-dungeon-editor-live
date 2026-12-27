//! The shared edge of an excavation and the laid roof it exposes.

use crate::caves::{CAVE, CUT_SIDES, bore_riser};
use crate::level::{FLOOR, Slab, WALL};
use crate::masonry::RAW;
use gem_core::{breach::BoreRoof, land::BORE_GRID, looks::built_of, map::Floor};
use gem_matter::Stuff;

// Both the sixteen excavation columns and the twenty-four masonry grains fit this lattice.
const GRID: usize = 48;
const WIDTH: f32 = 1. / GRID as f32;
const BORE: usize = BORE_GRID as usize;
const _: () = assert!(GRID % BORE == 0 && GRID % gem_core::paving::TILE as usize == 0);

#[derive(Clone, Copy, PartialEq)]
enum Surface {
    Rock(f32),
    Laid { top: f32, bottom: f32, of: Stuff },
    Air(f32),
}

impl Surface {
    fn top(self) -> f32 {
        match self { Self::Rock(z) | Self::Air(z) | Self::Laid { top: z, .. } => z }
    }
}

fn looked(of: Stuff) -> u8 {
    if of == Stuff::Iron { gem_matter::lay::IRON as u8 } else { built_of(of) as u8 }
}

pub(crate) fn draw(f: &Floor, at: (i32, i32), bed: f32, roof: &BoreRoof, ends: [u8; 4], slabs: &mut Vec<Slab>) {
    let (x, y) = (at.0 as f32, at.1 as f32);
    let tile = (at.1 * f.w + at.0) as usize;
    let port = f.shaft_port(tile, false);
    let world = |u: usize, v: usize| (x + (u as f32 + 0.5) * WIDTH, y + (v as f32 + 0.5) * WIDTH);
    let exposed = |u: usize, v: usize| roof.exposed[v * BORE / GRID] & (1 << (u * BORE / GRID)) != 0;
    let columns: [[Surface; BORE]; BORE] = std::array::from_fn(|v| std::array::from_fn(|u| {
        let (px, py) = (x + (u as f32 + 0.5) / BORE as f32, y + (v as f32 + 0.5) / BORE as f32);
        if let Some(port) = port.filter(|p| p.contains(px, py)) { Surface::Air(port.surface) }
        else if roof.exposed[v] & (1 << u) != 0 { Surface::Air(roof.lip) }
        else { Surface::Rock(f.bore_bed(px, py).unwrap_or(bed)) }
    }));
    let mut surface: [[Surface; GRID]; GRID] = std::array::from_fn(|v| std::array::from_fn(|u| columns[v * BORE / GRID][u * BORE / GRID]));
    let cell = |p: f32, base: f32| ((p - base) * GRID as f32).round().clamp(0., GRID as f32) as usize;
    for p in &roof.pieces {
        let [a, b, u, v] = [cell(p.from[0], x), cell(p.from[1], y), cell(p.to[0], x), cell(p.to[1], y)];
        for (v, row) in surface.iter_mut().enumerate().take(v).skip(b) {
            for (u, floor) in row.iter_mut().enumerate().take(u).skip(a) {
                if exposed(u, v) && p.to[2] >= floor.top() {
                    *floor = Surface::Laid { top: p.to[2], bottom: p.from[2], of: p.of };
                }
            }
        }
    }

    let mut drawn = [[false; GRID]; GRID];
    for v in 0..GRID {
        for u in 0..GRID {
            let floor = surface[v][u];
            let (tag, layer, ink) = match floor {
                Surface::Rock(_) => (CAVE, 0, ends),
                Surface::Laid { of, .. } => (RAW, looked(of), [0; 4]),
                Surface::Air(_) => continue,
            };
            if drawn[v][u] { continue; }
            let right = (u + 1..GRID).find(|&a| drawn[v][a] || surface[v][a] != floor).unwrap_or(GRID);
            let bottom = (v + 1..GRID).find(|&b| (u..right).any(|a| drawn[b][a] || surface[b][a] != floor)).unwrap_or(GRID);
            for row in &mut drawn[v..bottom] { row[u..right].fill(true); }
            slabs.push(Slab { pos: [x + u as f32 * WIDTH, y + v as f32 * WIDTH, floor.top(), floor.top()],
                size: [(right - u) as f32 * WIDTH, (bottom - v) as f32 * WIDTH],
                meta: [FLOOR, layer, 0, tag], ends: ink, ..Default::default() });
        }
    }

    for (v, row) in surface.iter().enumerate() {
        for (u, &here) in row.iter().enumerate() {
            let (cx, cy) = world(u, v);
            for (side, (dx, dy)) in CUT_SIDES.into_iter().enumerate() {
                let (a, b) = (u as i32 + dx, v as i32 + dy);
                let (px, py) = (cx + dx as f32 * WIDTH, cy + dy as f32 * WIDTH);
                let there = if (0..GRID as i32).contains(&a) && (0..GRID as i32).contains(&b) { surface[b as usize][a as usize] }
                else if !f.inside(px.floor() as i32, py.floor() as i32) || f.floor_hole(f.idx(px, py)) { continue; }
                else { Surface::Rock(f.bare_at(px, py).min(bed)) };
                let (west, north) = (x + (u as f32 + (dx > 0) as u8 as f32) * WIDTH, y + (v as f32 + (dy > 0) as u8 as f32) * WIDTH);
                match there {
                    Surface::Rock(high) if here.top() < high => {
                        bore_riser(f, (west, north), (px, py), side, (here.top(), high), WIDTH, slabs);
                    }
                    Surface::Laid { top, bottom, of } if here.top() < top => {
                        let low = here.top().max(bottom);
                        slabs.push(Slab { pos: [west, north, low, low], size: [WIDTH, top - low],
                            meta: [WALL + side as u8, looked(of), 0, RAW], ..Default::default() });
                    }
                    _ => {}
                }
            }
        }
    }
}
