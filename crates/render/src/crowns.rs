//! The crowns next to the eye, for the shade they throw: `crowns` in `sky.wgsl`.

use crate::level::Level;
use gem_core::{World, green::is_tree, props::stance};
use gem_matter::tree::crown;

/// How many throw a shade, and from how far off nobody would see it.
const MANY: usize = 16;
const FAR: f32 = 30.;

/// The nearest ones first, two texels each; nothing where there is no sky.
/// `sun`: the way to it, for that is the same at every point of the picture.
pub fn near(w: &World, level: &Level, eye: [f32; 3], sun: [f32; 3]) -> [[f32; 4]; MANY * 2] {
    let mut out = [[0.; 4]; MANY * 2];
    if !w.sky.on { return out; }
    let far = |t: &gem_core::map::Thing| (t.x - eye[0]).hypot(t.y - eye[1]);
    let mut all: Vec<_> = w.floor.things.iter().enumerate().filter(|(i, t)| !t.gone && (is_tree(t.kind) || gem_core::elder::is_elder(t.kind)) && far(t) < FAR && w.prop(*i).is_none_or(|p| p.body.left as usize * 2 > p.body.skin.len())).map(|(_, t)| t).collect();
    all.sort_by(|a, b| far(a).total_cmp(&far(b)).then(a.id.cmp(&b.id)));
    for (k, t) in all.into_iter().take(MANY).enumerate() {
        let Some((f, _)) = stance(t) else { continue };
        let (wide, low, top) = crown(f);
        out[k * 2] = [t.x, t.y, level.ground_at(t.x, t.y) + (low + top) * 0.5, 1. / wide];
        let high = 2. / (top - low);
        let d = [sun[0] / wide, sun[1] / wide, sun[2] * high];
        let long = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        out[k * 2 + 1] = [d[0] / long, d[1] / long, d[2] / long, high];
    }
    out
}
