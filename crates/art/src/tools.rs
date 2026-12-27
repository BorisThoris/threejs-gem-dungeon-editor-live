//! One row under the pages for the tools. The menu gets the very grains that lie on the floor, from the side.

use crate::{Atlas, Rect};
use gem_matter::{Act, Figure::{self, *}, V, plan, pose};

const SIDE: usize = 48;
const SPACE: usize = SIDE + 2;
fn tools() -> impl Iterator<Item = Figure> {
    Figure::ALL.iter().copied().filter(|f| f.is_tool() || matches!(f, WPistol | WBlunderbuss | WBailiff | WSurveyor | WRam | WCaster | ThrowingStar))
}

impl Atlas {
    pub fn weapon(&self, f: Figure) -> Rect { self.tools[f as usize] }

    pub(crate) fn stock(&mut self) {
        let w = self.w as usize;
        let across = w / SPACE;
        if across == 0 { return; }
        let top = self.h as usize;
        self.h += (tools().count().div_ceil(across) * SPACE) as u32;
        self.color.resize(w * self.h as usize * 4, 0);
        self.aux.resize(self.color.len(), 0);
        let mut parts = vec![];
        for (i, f) in tools().enumerate() {
            let (x, y) = (i % across * SPACE + 1, top + i / across * SPACE + 1);
            let p = plan(f);
            pose(f, Act::Idle, 0., &mut parts);
            // From the side, whichever way it is held: its length goes across the page with the point to the right, and one looks along where it is thinnest.
            let outer = || p.slots.iter().filter(|s| !s.core).map(|s| (parts[s.part as usize].put(s.at), parts[s.part as usize].face(s.normal), s.rgb));
            let axis = |v: V, k: usize| [v.0, v.1, v.2][k];
            let mut ways = [0, 1, 2].map(|k| (outer().fold((f32::MAX, f32::MIN), |(l, m), (v, ..)| (l.min(axis(v, k)), m.max(axis(v, k)))), k)).map(|((l, m), k)| (m - l, k));
            ways.sort_by(|a, b| b.0.total_cmp(&a.0));
            let [long, high, thin] = ways.map(|w| w.1);
            let points = || outer().map(|(v, n, rgb)| {
                let light = 1.05 + 0.25 * axis(n, high) + 0.12 * axis(n, thin);
                (-axis(v, long), axis(v, high), axis(v, thin), rgb.map(|c| (c as f32 * light) as u8))
            });
            let (left, right, low, high) = points().fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |(l, r, b, t), (a, h, ..)| (l.min(a), r.max(a), b.min(h), t.max(h)));
            let scale = (SIDE - 4) as f32 / (right - left).max(high - low).max(p.grain);
            let radius = (scale * p.grain * 0.61).max(0.65);
            let mut depth = [f32::MIN; SIDE * SIDE];
            let pixels = |at: f32| (at - radius).round() as usize..=((at + radius).round() as usize).min(SIDE - 1);
            for (a, h, d, rgb) in points() {
                let (u, v) = ((a - (left + right) * 0.5) * scale + 23.5, ((low + high) * 0.5 - h) * scale + 23.5);
                for py in pixels(v) { for px in pixels(u) {
                    let dist = (py as f32 - v).hypot(px as f32 - u);
                    let z = &mut depth[py * SIDE + px];
                    if dist > radius + 0.1 || *z >= d { continue; }
                    *z = d;
                    let j = ((y + py) * w + x + px) * 4;
                    self.color[j..j + 3].copy_from_slice(&rgb);
                    self.color[j + 3] = 255;
                } }
            }
            // A one-pixel border keeps a narrow edge legible on either colour of paper.
            for py in 1..SIDE - 1 { for px in 1..SIDE - 1 {
                let i = py * SIDE + px;
                if depth[i] == f32::MIN && [i - 1, i + 1, i - SIDE, i + SIDE].iter().any(|&k| depth[k] != f32::MIN) {
                    let j = ((y + py) * w + x + px) * 4;
                    self.color[j..j + 4].copy_from_slice(&[25, 18, 24, 230]);
                }
            } }
            // Only as much of the square as something is drawn on, edge and all.
            let drawn = |px: usize, py: usize| self.color[((y + py) * w + x + px) * 4 + 3] != 0;
            let rows: Vec<usize> = (0..SIDE).filter(|&py| (0..SIDE).any(|px| drawn(px, py))).collect();
            let cols: Vec<usize> = (0..SIDE).filter(|&px| (0..SIDE).any(|py| drawn(px, py))).collect();
            let (Some(&x0), Some(&x1), Some(&y0), Some(&y1)) = (cols.first(), cols.last(), rows.first(), rows.last()) else { continue };
            let (wide, tall) = (x1 - x0 + 1, y1 - y0 + 1);
            self.tools[f as usize] = Rect { x: (x + x0) as u16, y: (y + y0) as u16, w: wide as u16, h: tall as u16, ax: (wide / 2) as i16, ay: (tall - 1) as i16 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tool_has_its_own_grains_in_the_satchel() {
        let a = Atlas::load();
        let mut pictures = vec![];
        for f in tools() {
            let r = a.weapon(f);
            assert!(r.w >= r.h, "{f:?} lies on its page, and is no higher than wide: {r:?}");
            assert!(r.w > 0 && r.h > 0 && u32::from(r.x + r.w) <= a.w && u32::from(r.y + r.h) <= a.h, "{f:?} {r:?}");
            let mut image = vec![];
            for y in r.y..r.y + r.h {
                let from = (y as usize * a.w as usize + r.x as usize) * 4;
                image.extend_from_slice(&a.color[from..from + 4 * r.w as usize]);
            }
            assert!(image.chunks_exact(4).filter(|c| c[3] == 255).count() > 30 && !pictures.contains(&image), "{f:?}");
            pictures.push(image);
        }
    }
}
