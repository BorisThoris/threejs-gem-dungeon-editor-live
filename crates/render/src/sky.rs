//! What is over the land: where the sun and the moon stand, what colour they and the air are, for `compose.wgsl` to draw and to
//! light by. Below ground all of it is nothing, and costs nothing.

use crate::camera::V3;
use crate::palette;

/// How far there is something to be seen, under a sky and under a roof.
pub const FAR_ABOVE: f32 = 460.;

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

/// Under the ground: no light and no sky, but earth has its colour there too (`EARTH` in level.rs).
impl Default for Day { fn default() -> Day { let o = [0.; 3]; Day { to: o, light: o, fill: o, top: o, low: o, sun: o, moon: o, stars: 0., cloud: 0., tints: palette::stuff() } } }
fn ramp(a: f32, b: f32, v: f32) -> f32 { let k = ((v - a) / (b - a)).clamp(0., 1.); k * k * (3. - 2. * k) }

/// The lights that fall, as the shader has them: where from and how bright, where to and how far on. One that comes down is
/// below 0, and its tail ends where the thing itself is seen from here.
pub fn falls(w: &gem_core::World, star: Option<(f32, f32, f32, f32)>, eye: V3, ground: impl Fn(f32, f32) -> f32) -> [[f32; 4]; 8] {
    let mut out = [[0.; 4]; 8];
    for (k, l) in w.falling().iter().take(4).enumerate() {
        let (mut to, mut t, mut bright) = (l.to, l.t, l.bright);
        if l.real {
            let Some((x, y, h, _)) = star else { continue };
            let d = [x - eye[0], y - eye[1], h + ground(x, y) - eye[2]];
            let far = d[0].hypot(d[1]).hypot(d[2]).max(0.1);
            (to, t, bright) = ((d[0] / far, d[1] / far, d[2] / far), 1., -bright);
        }
        else { bright *= (t * 8.).min((1. - t) * 5.).clamp(0.02, 1.); }
        (out[k * 2], out[k * 2 + 1]) = ([l.from.0, l.from.1, l.from.2, bright], [to.0, to.1, to.2, t]);
    }
    out
}
/// What is up there now and then: a red moon, lights in the north, lanterns, a rainbow, 0 to 1 each.
pub fn omens(s: &gem_core::sky::Sky) -> [f32; 4] {
    use gem_core::nights::Night;
    let (deep, is) = (s.deep(), |n| (s.night_is() == n) as u8 as f32);
    [is(Night::Red) * deep, s.heavens.most(), is(Night::Lanterns) * deep, s.bow()]
}
impl Day {
    /// By a red moon the night has another colour, and is no darker for it.
    pub fn redden(&mut self, much: f32) {
        if much <= 0. { return; }
        let to = |v: V3, c: V3, k: f32| -> V3 { let l = (v[0] + v[1] + v[2]) / (c[0] + c[1] + c[2]); [0, 1, 2].map(|i| v[i] + (c[i] * l - v[i]) * k * much) };
        for (k, c, by) in [(palette::MOONLIGHT, [1., 0.2, 0.12], 0.9), (palette::SHADE, [0.6, 0.18, 0.5], 0.5), (palette::SKY_LOW, [0.7, 0.14, 0.22], 0.6), (palette::SKY_MID, [0.4, 0.12, 0.42], 0.45), (palette::HAZE, [0.6, 0.16, 0.34], 0.5),
            (palette::CLOUD_LIT, [0.8, 0.26, 0.3], 0.75), (palette::CLOUD_SHADE, [0.5, 0.14, 0.32], 0.7), (palette::RIDGE_NEAR, [0.4, 0.1, 0.3], 0.6), (palette::RIDGE_FAR, [0.5, 0.13, 0.33], 0.6)] {
            let t = &mut self.tints[k];
            let v = to([t[0], t[1], t[2]], c, by);
            t[..3].copy_from_slice(&v);
        }
        let own = |k: usize| -> V3 { [self.tints[k][0], self.tints[k][1], self.tints[k][2]] };
        (self.fill, self.low) = (own(palette::SHADE), own(palette::SKY_LOW));
        if self.to == self.moon { self.light = to(self.light, [1., 0.2, 0.12], 0.9); }
    }
}

/// The sky at an hour, 0 to 24, with the moon so far on in its round. The sun is up from six to six, and stands in the south at noon.
pub fn day(hour: f32, cloud: f32, age: f32) -> Day {
    let (sun, moon): (V3, V3) = (gem_core::sky::sun_way(hour).into(), { let m = gem_core::heavens::moon_way(hour, age); [m.0, m.1, m.2] });
    let lit = gem_core::heavens::moon_lit(age);
    let mut tints = palette::at(palette::Place::Fair, hour, cloud);
    // How much the stars have to do alone: nothing by day, and all of it in a night without a moon.
    let none = (1. - gem_core::heavens::moon_lit(age) * ramp(0., 0.3, moon[2])) * (1. - ramp(-0.35, -0.02, sun[2]));
    for k in [palette::SHADE, palette::BOUNCE] { for c in 0..3 { tints[k][c] *= 1. + gem_core::tuning::heavens::STARLIGHT * none; } }
    // Clouds have no light but what falls on them.
    for k in [palette::CLOUD_LIT, palette::CLOUD_SHADE] { for c in 0..3 { tints[k][c] *= 1. - 0.6 * none; } }
    let own = |k: usize| -> V3 { [tints[k][0], tints[k][1], tints[k][2]] };
    // Whichever is up lights, and neither does when they hand over.
    let shines = ramp(0.02, 0.16, sun[2]);
    // Beside a full moon the faint stars are not to be seen.
    let drowned = 1. - 0.3 * lit * ramp(0., 0.3, moon[2]);
    let (to, light, much) = if sun[2] > 0.02 { (sun, own(palette::SUN), shines) } else { (moon, own(palette::MOONLIGHT), lit * ramp(0., 0.3, moon[2]) * (1. - ramp(-0.2, 0.02, sun[2]))) };
    let mut day = Day { to, light: light.map(|c| c * much), fill: own(palette::SHADE), top: own(palette::SKY_TOP), low: own(palette::SKY_LOW), sun, moon, stars: (1. - ramp(-0.35, -0.02, sun[2])) * (1. - cloud) * drowned, cloud, tints };
    // How much of its light the sun has just now, for a place that has another sun.
    day.tints[palette::SUN][3] = if sun[2] > 0.02 { shines } else { 0. };
    day
}

/// What is left of the glare after so long, 1 and then less. While one place still pours into the other nobody has seen the light yet, so
/// nothing of it is spent.
pub fn blink(left: f32, dt: f32, pouring: bool) -> f32 { if pouring { left } else { (left - dt / 1.5).max(0.) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_red_moon_is_red_and_no_darker() {
        let (was, mut now) = (day(0., 0., 0.5), day(0., 0., 0.5));
        now.redden(1.);
        assert!(was.light[2] > was.light[0] && now.light[0] > 2. * now.light[2]);
        for (a, b) in [(was.light, now.light), (was.fill, now.fill), (was.low, now.low)] { assert!(((a[0] + a[1] + a[2]) - (b[0] + b[1] + b[2])).abs() < 1e-3); }
        let mut noon = day(12., 0., 0.5);
        noon.redden(0.);
        assert_eq!(noon.light, day(12., 0., 0.5).light);
    }
    /// Earth comes through walls down there, and a place without a sky still has to say what colour it is.
    #[test]
    fn earth_has_a_colour_under_the_ground() {
        let (below, noon) = (Day::default().tints, day(12., 0., 0.5).tints);
        for name in ["path_dark", "path_light"] { let k = palette::NAMES.iter().position(|n| n.0 == name).unwrap(); assert!(below[k] == noon[k] && below[k][0] > 0.05, "{name}: {:?}", below[k]); }
        assert_eq!((below[palette::SUN], below[palette::SKY_TOP]), ([0.; 4], [0.; 4]));
    }
    /// Without a moon a night is darker, and still nobody is blind in it.
    #[test]
    fn a_night_without_a_moon_is_dark_and_not_black() {
        let sum = |v: V3| v[0] + v[1] + v[2];
        let (full, new) = (day(0., 0., 0.5), day(0., 0., 0.));
        assert!(sum(new.light) == 0. && sum(full.light) > 0. && sum(new.fill) > 1.3 * sum(full.fill) && sum(new.fill) < sum(full.fill) + sum(full.light));
        assert_eq!(day(12., 0., 0.).fill, day(12., 0., 0.5).fill);
    }
    /// Night is dark, noon is bright, and nothing jumps when the sun hands over to the moon.
    #[test]
    fn the_light_goes_round() {
        let sum = |v: V3| v[0] + v[1] + v[2];
        assert!(sum(day(12., 0., 0.5).light) > 8. * sum(day(0., 0., 0.5).light) && sum(day(12., 0., 0.5).fill) > 4. * sum(day(0., 0., 0.5).fill));
        // In ten seconds of the clock nothing changes by as much as a fiftieth of noon, though the light's direction does all at once.
        let noon = sum(day(12., 0., 0.5).light);
        for m in 0..24 * 360 {
            let (a, b) = (day(m as f32 / 360., 0., 0.5), day((m + 1) as f32 / 360. % 24., 0., 0.5));
            for (x, y) in [(a.light, b.light), (a.fill, b.fill), (a.top, b.top), (a.low, b.low)] { assert!((sum(x) - sum(y)).abs() < noon / 50., "a jump at {:.2}", m as f32 / 360.); }
            let turned = a.to[0] * b.to[0] + a.to[1] * b.to[1] + a.to[2] * b.to[2] < 0.99;
            assert!(!turned || sum(a.light).max(sum(b.light)) < 0.05, "the shadows turn round in full light at {:.2}", m as f32 / 360.);
            assert!(a.to[2] > 0. || sum(a.light) < 0.02, "light from under the ground at {:.2}", m as f32 / 360.);
        }
    }
    #[test]
    fn the_glare_waits_until_there_is_light_to_see() {
        let after = |pouring: bool, secs: f32| (0..(secs * 60.) as u32).fold(1., |left, _| blink(left, 1. / 60., pouring));
        assert_eq!(after(true, 1.15), 1., "spent before anybody saw it");
        assert!(after(false, 0.5) > 0.6 && after(false, 1.6) == 0., "over in a second and a half");
    }
}
