//! Rays through the saved lattice of a detached roof or bearer.

use crate::lost::Lost;
use crate::masonry::{box_span, grain_ray};
use gem_matter::{GRAIN, ROOF_TILE_LAYERS, ROOF_TILE_SIDE, V};

impl Lost {
    /// The first held slot along a line whose height is measured over the piece's ground.
    pub(super) fn roof_ray(&self, eye: V, direction: V, reach: f32) -> Option<(f32, usize)> {
        let pose = self.parts.first()?;
        let a = pose.turn.back(eye - pose.at) + V(0.5, 0.5, 0.);
        let v = pose.turn.back(direction);
        let (a, v) = ([a.0, a.1, a.2], [v.0, v.1, v.2]);
        let side = ROOF_TILE_SIDE;
        let hi = [side as i32, side as i32, ROOF_TILE_LAYERS as i32];
        let span = box_span(a, v, ([0.; 3], hi.map(|n| n as f32 * GRAIN)), (0., reach))?;
        let slot = |[x, y, z]: [i32; 3]| (z as usize * side + y as usize) * side + x as usize;
        grain_ray(a, v, [0; 3], hi, span, |g| self.body.skin[slot(g)].held).map(|(d, g)| (d, slot(g)))
    }
}
