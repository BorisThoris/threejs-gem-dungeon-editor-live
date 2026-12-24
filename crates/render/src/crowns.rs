//! The crowns next to the eye, for the shade they throw: `crowns` in `sky.wgsl`.

use crate::level::Level;
use gem_core::{World, green::is_tree, props::stance};
use gem_matter::tree::crown;

/// How many throw a shade, and from how far off nobody would see it.
const MANY: usize = 16;
const FAR: f32 = 30.;

/// The nearest ones first, two texels each; nothing where there is no sky.
/// `sun`: the way to it, for that is the same at every point of the picture. `most`: how many may throw a shade; whoever is next in
/// line comes in by nothing, so no shade ever starts or ends with a jump.
pub fn near(w: &World, level: &Level, eye: [f32; 3], sun: [f32; 3], most: usize) -> [[f32; 4]; MANY * 2] {
    let mut out = [[0.; 4]; MANY * 2];
    if !w.sky.on { return out; }
    let far = |t: &gem_core::map::Thing| (t.x - eye[0]).hypot(t.y - eye[1]);
    let mut all: Vec<_> = w.floor.things.iter().enumerate().filter(|(i, t)| !t.gone && (is_tree(t.kind) || gem_core::elder::is_elder(t.kind)) && far(t) < FAR && w.prop(*i).is_none_or(|p| p.body.left as usize * 2 > p.body.skin.len())).map(|(_, t)| t).collect();
    all.sort_by(|a, b| far(a).total_cmp(&far(b)).then(a.id.cmp(&b.id)));
    let most = most.min(MANY);
    let next = all.get(most).map_or(FAR, |t| far(t));
    let mut k = 0;
    for t in all.into_iter().take(most) {
        let Some((f, _)) = stance(t) else { continue };
        let (wide, low, top) = crown(f);
        // Its shade draws in to nothing on the way there, and goes and comes with the leaves.
        let all = drawn_in(far(t), next) * (1. - (w.leaves.of(t.id) - 1.).abs());
        if all < 0.02 { continue; }
        out[k * 2] = [t.x, t.y, level.ground_at(t.x, t.y) + (low + top) * 0.5, 1. / (wide * all)];
        let high = 2. / (top - low);
        let d = [sun[0] / wide, sun[1] / wide, sun[2] * high];
        let long = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        out[k * 2 + 1] = [d[0] / long, d[1] / long, d[2] / long, high / all];
        k += 1;
    }
    out
}
/// How much is left of what is so far off, when what comes next in line is at `next`: all of it until close to there, then ever less.
pub(crate) fn drawn_in(far: f32, next: f32) -> f32 { ((next - far) / (next * 0.3).max(1e-3)).clamp(0., 1.) }

#[cfg(test)]
mod tests {
    use super::*;
    const SUN: [f32; 3] = [0.5, 0.2, 0.84];
    /// How far the shade of each crown reaches, by where the tree is.
    fn reach(w: &World, l: &Level, x: f32, most: usize) -> Vec<([f32; 2], f32)> { near(w, l, [x, 12., 1.6], SUN, most).chunks(2).take_while(|a| a[0][3] > 0.).map(|a| ([a[0][0], a[0][1]], 1. / a[0][3])).collect() }
    fn wood(year: f32) -> (World, Level) { let mut w = World::lab_wood(3, 40); w.lab_year(year); let mut l = Level::default(); l.build(&w.floor); (w, l) }
    /// Whoever walks through a wood sees no shade start or end with a jump, however few there may be.
    #[test]
    fn no_shade_jumps() {
        let (w, l) = wood(1.);
        for most in [4, MANY] {
            let mut was = reach(&w, &l, 4., most);
            assert!(!was.is_empty() && was.len() <= most);
            for k in 1..400 {
                let now = reach(&w, &l, 4. + k as f32 * 0.04, most);
                for (a, b) in [(&was, &now), (&now, &was)] { for (at, r) in a { let o = b.iter().find(|o| o.0 == *at).map_or(0., |o| o.1); assert!((r - o).abs() < 0.35, "at step {k} of {most}: {r} and {o}"); } }
                was = now;
            }
        }
    }
    /// What has let its leaves go throws no shade to speak of, and what keeps its needles does.
    #[test]
    fn bare_crowns_let_the_sun_through() {
        let of = |year| { let (w, l) = wood(year); reach(&w, &l, 12., MANY).into_iter().filter(|a| w.floor.things.iter().any(|t| [t.x, t.y] == a.0 && t.kind != gem_core::map::ThingKind::Pine)).count() };
        assert!(of(1.) > 3 && of(3.) == 0, "{} in summer, {} in winter", of(1.), of(3.));
    }
}
