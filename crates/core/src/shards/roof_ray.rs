//! Rays through the saved lattice of a detached roof or bearer.

use crate::lost::Lost;
use crate::masonry::{box_span, grain_ray};
use gem_matter::same::Alike;
use gem_matter::{GRAIN, ROOF_TILE_LAYERS, ROOF_TILE_SIDE, Stuff, V};

const SIZE: [i32; 3] = [ROOF_TILE_SIDE as i32, ROOF_TILE_SIDE as i32, ROOF_TILE_LAYERS as i32];

fn slot([x, y, z]: [i32; 3]) -> usize {
    (z as usize * ROOF_TILE_SIDE + y as usize) * ROOF_TILE_SIDE + x as usize
}

impl Lost {
    /// The first held slot along a line whose height is measured over the piece's ground.
    pub(super) fn roof_ray(&self, eye: V, direction: V, reach: f32) -> Option<(f32, usize)> {
        let pose = self.parts.first()?;
        let a = pose.turn.back(eye - pose.at) + V(0.5, 0.5, 0.);
        let v = pose.turn.back(direction);
        let (a, v) = ([a.0, a.1, a.2], [v.0, v.1, v.2]);
        let span = box_span(a, v, ([0.; 3], SIZE.map(|n| n as f32 * GRAIN)), (0., reach))?;
        grain_ray(a, v, [0; 3], SIZE, span, |g| self.body.skin[slot(g)].held).map(|(d, g)| (d, slot(g)))
    }

    /// The nearest held grain touched by a ball measured over the piece's ground.
    pub(super) fn roof_touches(&self, at: V, radius: f32) -> Option<Stuff> {
        let pose = self.parts.first()?;
        let p = pose.turn.back(at - pose.at) + V(0.5, 0.5, 0.);
        let p = [p.0 / GRAIN, p.1 / GRAIN, p.2 / GRAIN];
        let r = radius / GRAIN;
        let axis = |k: usize| (p[k] - r).floor().larger(0.) as i32..((p[k] + r).ceil() as i32).smaller(SIZE[k]);
        let apart = |i, p: f32| { let d = p - i as f32; let n = (-d).larger(d - 1.).larger(0.); n * n };
        let (mut closest, mut stuff) = (r * r, None);
        for z in axis(2) { for y in axis(1) { for x in axis(0) {
            let s = &self.body.skin[slot([x, y, z])];
            if !s.held { continue; }
            let d = apart(x, p[0]) + apart(y, p[1]) + apart(z, p[2]);
            if d < closest {
                if d == 0. { return Some(s.stuff); }
                (closest, stuff) = (d, Some(s.stuff));
            }
        } } }
        stuff
    }
}
