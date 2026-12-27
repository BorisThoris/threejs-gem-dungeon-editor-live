//! What comes down out of the sky, drawn: a drop is a short line of grains along its way, and jumps where it lands; a flake is one grain.
//! Where they are is `World::drops`' to say.

use crate::grains::{Dot, dot};
use gem_core::{World, drops::Falling};
use gem_matter::{GRAIN, Stuff, V};

/// How long a drop is on its way; and for so many seconds what it throws up is seen, so high and so wide.
const LONG: f32 = 0.14;
// Up to four grains along the drop, three on impact, one per flake.
// Even with no culling this cannot emit more than 4,624 grains (2,704 on web).
const TRAIL: usize = 4;
const _: () = {
    use gem_core::tuning::drops::*;
    let budget = if cfg!(target_arch = "wasm32") { 2704 } else { 4624 };
    assert!(TRAIL >= 3 && TILES * RAIN.many as usize * TRAIL <= budget && TILES * FLAKES.many as usize <= budget);
};
const JUMPS: (f32, f32, f32) = (0.12, 0.09, 0.07);
/// How much of a grain is seen of a drop or a flake: before the eye a splinter of one, or it would hide the rest, and more the further off.
fn seen(far: f32) -> f32 { GRAIN * (0.25 + 0.07 * far).min(0.85) }
/// Nearer to the eye than this none is drawn: it would hide the rest.
const CLEAR: f32 = 0.7;

/// `calm`: nothing moves over the whole picture, for whoever has asked for that, and only where they land is seen.
pub fn draw(w: &World, eye: [f32; 3], fwd: [f32; 3], ahead: f32, calm: bool, to: &mut Vec<Dot>) {
    let n = V(-fwd[0], -fwd[1], 0.55 - fwd[2]).norm();
    let (snows, wet) = (w.sky.snows(), Stuff::Water.row().flow.map_or([255; 3], |f| f.rgb));
    let pale = |c: [u8; 3], k: f32| c.map(|c| (c as f32 + (255. - c as f32) * k) as u8);
    w.drops(eye[0], eye[1], ahead, |Falling { at: (x, y, z), goes, down }| {
        let (dx, dy) = (x - eye[0], y - eye[1]);
        let far = dx * dx + dy * dy;
        if dx * fwd[0] + dy * fwd[1] < -0.5 || far < CLEAR * CLEAR { return; }
        let side = seen(far.sqrt());
        if snows { if !calm || down.is_some() { to.push(dot(V(x, y, z), side, 0, [236, 240, 246], 0, n, 0, 0)); } return; }
        match down {
            None if calm => {}
            None => { let v = V(goes.0, goes.1, goes.2).norm(); for k in 0..((LONG / side) as usize).min(TRAIL) { to.push(dot(V(x, y, z) - v * (k as f32 * side), side, 0, pale(wet, 0.55), 0, n, 0, 8)); } }
            Some(ago) if ago < JUMPS.0 => {
                let u = ago / JUMPS.0;
                for k in 0..3 { let a = k as f32 * 2.1 + x * 40.; to.push(dot(V(x + a.cos() * JUMPS.2 * u, y + a.sin() * JUMPS.2 * u, z + JUMPS.1 * 4. * u * (1. - u) + 0.01), side, 0, pale(wet, 0.7), 0, n, 0, 8)); }
            }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{Input, sky::Weather};

    #[test]
    fn calm_keeps_only_contacts_and_the_grain_cost_is_bounded() {
        for (rain, snow, warm) in [(1., 0., 12.), (0., 1., -5.)] {
            let mut w = World::lab_glade(3, Weather { hour: 12., cloud: 1., rain, snow, mist: 0., wind: 3., warm });
            for _ in 0..600 { w.step(&Input::default()); }
            let count = |calm| {
                let mut dots = Vec::new();
                draw(&w, [18., 16., 1.5], [1., 0., 0.], 0., calm, &mut dots);
                dots.len()
            };
            let (calm, all) = (count(true), count(false));
            assert!(calm > 0 && calm < all && all <= if cfg!(target_arch = "wasm32") { 2704 } else { 4624 }, "{calm} / {all}");
        }
    }
}
