//! The crowns next to the eye, for the shade they throw: `crowns` in `common.wgsl`.

use crate::level::Level;
use gem_core::{World, green::is_tree, props::stance};
use gem_matter::tree::crown;

/// How many throw a shade, and from how far off nobody would see it.
const MANY: usize = 16;
const FAR: f32 = 30.;

/// The nearest ones first, two texels each; nothing where there is no sky.
pub fn near(w: &World, level: &Level, eye: [f32; 3]) -> [[f32; 4]; MANY * 2] {
    let mut out = [[0.; 4]; MANY * 2];
    if !w.sky.on { return out; }
    let far = |t: &gem_core::map::Thing| (t.x - eye[0]).hypot(t.y - eye[1]);
    let mut all: Vec<_> = w.floor.things.iter().enumerate().filter(|(i, t)| !t.gone && (is_tree(t.kind) || gem_core::elder::is_elder(t.kind)) && far(t) < FAR && w.prop(*i).is_none_or(|p| p.body.left as usize * 2 > p.body.skin.len())).map(|(_, t)| t).collect();
    all.sort_by(|a, b| far(a).total_cmp(&far(b)).then(a.id.cmp(&b.id)));
    for (k, t) in all.into_iter().take(MANY).enumerate() {
        let Some((f, face)) = stance(t) else { continue };
        let (wide, low, top) = crown(f);
        out[k * 2] = [t.x, t.y, level.ground_at(t.x, t.y) + (low + top) * 0.5, wide];
        out[k * 2 + 1] = [(top - low) * 0.5, face + t.id as f32 * 1.7, 0., 0.];
    }
    out
}
