//! What there is to see by where no lamp falls: light that walls and floors have thrown back. It has the colour of the lamps and fires
//! round about and of what they fall on, so a room of brick is red in its corners and one lit by ether is blue. How much of it there
//! is stays the same everywhere: eyes open until they make something out, and nobody is ever blind.

use crate::camera::V3;
use gem_core::map::Floor;
use gem_core::{Light, LightKind, tread};
use gem_matter::Stuff;

/// How bright it is, as an eye weighs colours.
const DARK: f32 = crate::look::DIM;
/// So far off, in tiles, a wall or a lamp still counts, and at so far half as much.
const FAR: i32 = 5;
const HALF: f32 = 3.;
/// So much light near one is as good as it gets: then all of the colour is the lamps', and with none the eye tells hardly any.
const FULL: f32 = 1.2;
/// How much of its colour is left to an eye that has no light but this.
const TOLD: f32 = 0.45;

fn luma(c: V3) -> f32 { c[0] * 0.2627 + c[1] * 0.678 + c[2] * 0.0593 }
fn even(c: V3) -> V3 { let l = luma(c).max(1e-4); c.map(|v| v / l) }
/// What a stuff throws back of white light.
fn throws(s: Stuff) -> V3 { s.rgb().unwrap_or([112, 106, 102]).map(|c| (c as f32 / 255.).powf(2.2)) }

/// `color`: what a light gives, all of it.
pub fn light(f: &Floor, lights: &[Light], at: V3, color: impl Fn(&Light) -> V3) -> V3 {
    let near = |x: f32, y: f32| { let d = (x - at[0]).hypot(y - at[1]); 1. / (1. + (d / HALF).powi(2)) };
    let mut stone = [0.; 3];
    let (x, y) = (at[0].floor() as i32, at[1].floor() as i32);
    for (x, y) in (y - FAR..=y + FAR).flat_map(|y| (x - FAR..=x + FAR).map(move |x| (x, y))) {
        if x < 0 || y < 0 || x >= f.w || y >= f.h { continue; }
        let i = (y * f.w + x) as usize;
        let c = throws(if f.tiles[i].open() { tread::laid(f.built_at(i)).0 } else { f.faced(i) });
        let k = near(x as f32 + 0.5, y as f32 + 0.5);
        for n in 0..3 { stone[n] += c[n] * k; }
    }
    let mut lamps = [0.; 3];
    // The one in the hand is carried along, and is the least of what comes back: it shines away from whoever holds it.
    for l in lights { let (c, k) = (color(l), near(l.x, l.y) * if l.kind == LightKind::Lamp { 0.5 } else { 1. }); for n in 0..3 { lamps[n] += c[n] * k; } }
    let much = (luma(lamps) / FULL).clamp(0., 1.).sqrt();
    let (stone, lamps) = (even(stone), even(lamps));
    let c = even(std::array::from_fn(|n| stone[n] * (1. + (lamps[n] - 1.) * much)));
    c.map(|v| (1. + (v - 1.) * TOLD) * DARK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::World;
    use gem_core::burning::color;
    #[test]
    fn it_is_of_what_shines_there_and_never_less() {
        let w = World::lab(5);
        let at = [w.player.x, w.player.y, 1.];
        let one = |kind| Light { x: at[0] + 1., y: at[1], h: 1., radius: 6., kind };
        let by = |l: &[Light]| light(&w.floor, l, at, |l| color(l.kind, 1.));
        let (none, fire, ether) = (by(&[]), by(&[one(LightKind::Brazier)]), by(&[one(LightKind::Glim)]));
        println!("without {none:?}, by a fire {fire:?}, by ether {ether:?}");
        for c in [none, fire, ether] { assert!((luma(c) - DARK).abs() < 1e-3 && c.iter().all(|v| *v > 0.02), "{c:?}"); }
        assert!(fire[0] / fire[2] > none[0] / none[2] && none[0] / none[2] > ether[0] / ether[2], "red by a fire, blue by ether");
    }
}
