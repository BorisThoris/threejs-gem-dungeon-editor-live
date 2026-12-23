//! What is over the land: where the sun and the moon stand, what colour they and the air are, for `compose.wgsl` to draw and to
//! light by. Below ground all of it is nothing, and costs nothing.

use crate::camera::V3;

/// How far there is something to be seen, under a sky and under a roof.
pub const FAR_ABOVE: f32 = 150.;

/// As `common.wgsl` has it.
#[derive(Clone, Copy, Default)]
pub struct Day {
    /// Which way the light comes from; and how much of it is the sun's own.
    pub to: V3, pub light: V3, /// What comes from everywhere else over the ground; overhead; and at the horizon.
    pub fill: V3, pub top: V3, pub low: V3,
    /// Which way the sun and the moon are, whichever of them lights.
    pub sun: V3, pub moon: V3, /// 0 to 1: stars to be seen, and how much of the sky is cloud.
    pub stars: f32, pub cloud: f32,
}

fn mix(a: V3, b: V3, k: f32) -> V3 { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) }
fn unit(v: V3) -> V3 { let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt(); v.map(|c| c / l) }
fn ramp(a: f32, b: f32, v: f32) -> f32 { let k = ((v - a) / (b - a)).clamp(0., 1.); k * k * (3. - 2. * k) }

/// The sky at an hour, 0 to 24. The sun is up from six to six, and stands in the south at noon.
pub fn day(hour: f32, cloud: f32) -> Day {
    let a = (hour - 6.) / 12. * std::f32::consts::PI;
    let sun = unit([a.cos(), 0.55 + 0.1 * a.sin(), a.sin() * 0.95]);
    let moon = unit([-a.cos(), 0.4, -a.sin() * 0.8 + 0.05]);
    // By how high the sun is: night, the edge of the day, day.
    let (up, edge) = (ramp(-0.12, 0.25, sun[2]), ramp(-0.2, 0.02, sun[2]) * (1. - ramp(0.08, 0.45, sun[2])));
    let top = mix(mix([0.006, 0.01, 0.028], [0.09, 0.25, 0.62], up), [0.16, 0.17, 0.36], edge * 0.6);
    let low = mix(mix([0.018, 0.026, 0.05], [0.5, 0.66, 0.78], up), [1.0, 0.42, 0.16], edge * 0.75);
    let grey = 1. - 0.75 * cloud;
    let warm = mix([1.0, 0.45, 0.18], [1.0, 0.9, 0.72], ramp(0.05, 0.5, sun[2]));
    let shines = ramp(0.02, 0.2, sun[2]);
    let (to, light) = if sun[2] > 0.02 { (sun, warm.map(|c| c * 3.4 * shines * grey)) } else { (moon, [0.32, 0.42, 0.66].map(|c| c * 0.42 * ramp(0., 0.3, moon[2]) * (1. - ramp(-0.2, 0.02, sun[2])) * grey)) };
    let veil = |c: V3| { let g = (c[0] + c[1] + c[2]) / 3.; mix(c, [g * 0.95, g, g * 1.05], 0.7 * cloud) };
    Day { to, light, fill: mix([0.05, 0.07, 0.13], [0.52, 0.62, 0.78], up).map(|c| c * (1. - 0.25 * cloud)), top: veil(top), low: veil(low), sun, moon, stars: (1. - ramp(-0.2, 0.05, sun[2])) * (1. - cloud), cloud }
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
