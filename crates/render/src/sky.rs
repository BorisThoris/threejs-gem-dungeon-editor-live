//! What is over the land: where the sun and the moon stand, what colour they and the air are, for `compose.wgsl` to draw and to
//! light by. Below ground all of it is nothing, and costs nothing.

use crate::camera::V3;
use crate::palette;

/// How far there is something to be seen, under a sky and under a roof.
pub const FAR_ABOVE: f32 = 150.;

/// As `common.wgsl` has it.
#[derive(Clone, Copy)]
pub struct Day {
    /// Which way the light comes from; and how much of it is the sun's own.
    pub to: V3, pub light: V3, /// What comes from everywhere else over the ground; overhead; and at the horizon.
    pub fill: V3, pub top: V3, pub low: V3,
    /// Which way the sun and the moon are, whichever of them lights.
    pub sun: V3, pub moon: V3, /// 0 to 1: stars to be seen, and how much of the sky is cloud.
    pub stars: f32, pub cloud: f32, /// Everything the land is coloured by.
    pub tints: palette::Tints,
}

impl Default for Day { fn default() -> Day { let o = [0.; 3]; Day { to: o, light: o, fill: o, top: o, low: o, sun: o, moon: o, stars: 0., cloud: 0., tints: [[0.; 4]; palette::ROOM] } } }
fn unit(v: V3) -> V3 { let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(); v.map(|c| c / l) }
fn ramp(a: f32, b: f32, v: f32) -> f32 { let k = ((v - a) / (b - a)).clamp(0., 1.); k * k * (3. - 2. * k) }

/// The sky at an hour, 0 to 24. The sun is up from six to six, and stands in the south at noon.
pub fn day(hour: f32, cloud: f32) -> Day {
    let a = (hour - 6.) / 12. * std::f32::consts::PI;
    let sun = unit([a.cos(), 0.55 + 0.1 * a.sin(), a.sin() * 0.95]);
    let moon = unit([-a.cos(), 0.4, -a.sin() * 0.8 + 0.05]);
    let tints = palette::at(palette::Place::Fair, hour, cloud);
    let own = |k: usize| -> V3 { [tints[k][0], tints[k][1], tints[k][2]] };
    // Whichever is up lights, and neither does when they hand over.
    let shines = ramp(0.02, 0.16, sun[2]);
    let (to, light, much) = if sun[2] > 0.02 { (sun, own(palette::SUN), shines) } else { (moon, own(palette::MOONLIGHT), ramp(0., 0.3, moon[2]) * (1. - ramp(-0.2, 0.02, sun[2]))) };
    let mut day = Day { to, light: light.map(|c| c * much), fill: own(palette::SHADE), top: own(palette::SKY_TOP), low: own(palette::SKY_LOW), sun, moon, stars: (1. - ramp(-0.35, -0.02, sun[2])) * (1. - cloud), cloud, tints };
    // How much of its light the sun has just now, for a place that has another sun.
    day.tints[palette::SUN][3] = if sun[2] > 0.02 { shines } else { 0. };
    day
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Night is dark, noon is bright, and nothing jumps when the sun hands over to the moon.
    #[test]
    fn the_light_goes_round() {
        let sum = |v: V3| v[0] + v[1] + v[2];
        assert!(sum(day(12., 0.).light) > 8. * sum(day(0., 0.).light) && sum(day(12., 0.).fill) > 4. * sum(day(0., 0.).fill));
        // In ten seconds of the clock nothing changes by as much as a fiftieth of noon, though the light's direction does all at once.
        let noon = sum(day(12., 0.).light);
        for m in 0..24 * 360 {
            let (a, b) = (day(m as f32 / 360., 0.), day((m + 1) as f32 / 360. % 24., 0.));
            for (x, y) in [(a.light, b.light), (a.fill, b.fill), (a.top, b.top), (a.low, b.low)] { assert!((sum(x) - sum(y)).abs() < noon / 50., "a jump at {:.2}", m as f32 / 360.); }
            let turned = a.to[0] * b.to[0] + a.to[1] * b.to[1] + a.to[2] * b.to[2] < 0.99;
            assert!(!turned || sum(a.light).max(sum(b.light)) < 0.05, "the shadows turn round in full light at {:.2}", m as f32 / 360.);
            assert!(a.to[2] > 0. || sum(a.light) < 0.02, "light from under the ground at {:.2}", m as f32 / 360.);
        }
    }
}
