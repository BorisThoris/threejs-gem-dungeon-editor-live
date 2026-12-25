//! How what is struck off a thing flies: one rule for every stuff, by how the bank says it breaks and what it weighs. The rules say
//! how many grains of what went which way (`Ev::Off`); nothing here knows what was struck.

use super::swarm::{Birth, Kind};
use crate::camera::V3;
use gem_core::flakes::{EVERY_WAY, Flakes, How};
use gem_matter::{GRAIN, Stuff, bank::sears, breaks::Breaks};
use std::f32::consts::PI;

/// All of a small number, and of a large one as much as the eye tells apart: a wall that comes down is no more than this.
const ALL_OF: f32 = 48.;
const MOST: f32 = 420.;
/// Lighter than this it does not drop, it sinks.
const FLOATS: f32 = 0.2;

pub fn shown(lost: u32) -> usize { let n = lost as f32; if n <= ALL_OF { lost as usize } else { (ALL_OF + (n - ALL_OF) * 0.5).min(MOST) as usize } }
/// Grains to a splinter: the better a stuff holds when pulled, against how it holds when pressed, the further it tears.
pub fn long(s: Stuff) -> usize { let b = s.bears(); if matches!(b.breaks, Breaks::Blocks | Breaks::Splinters) { 1 + (4.6 * (b.pulled / b.pressed).min(1.).sqrt()) as usize } else { 1 } }

/// Of so many that burn as they fly the light is as bright as a torch's and more, and of fewer than so many there is none to speak of: a fuse
/// spits eight at every tick.
const BRIGHT: f32 = 70.;
const FEW: u32 = 9;
/// Most of what powder or air burns to is gas, and shines with the rest: for a grain of ash that is seen there were so many.
const GONE: f32 = 5.;
/// How hot they are as they fly off, in degrees, and seconds until most are out.
const FRESH: f32 = 1350.;
const OUT: f32 = 0.45;
/// The light of what flies off alight: how far, what colour and how long. What glows cold has its own colour, all else that of its heat.
pub fn light(f: &Flakes) -> Option<(f32, V3, f32)> {
    if f.how != How::Glowing || f.lost < FEW { return None; }
    // Twice as many shine twice as bright, but the eye does not see it so.
    let k = (f.lost as f32 * if f.of == Stuff::Ash { GONE } else { 1. } / BRIGHT).min(5.).sqrt();
    let hue = if f.of.row().glow > 0 { gem_matter::light::hue(f.rgb) } else { gem_matter::light::hot(FRESH) };
    Some((1. + 3.5 * k, hue.map(|c| c * k * gem_matter::light::bright(FRESH)), OUT))
}

/// The grains of it that are seen, from `at`. `n` is the way they go, `roll` gives 0 to 1.
pub fn fly(f: &Flakes, n: f32, at: V3, calm: bool, roll: &mut impl FnMut() -> f32, out: &mut Vec<Birth>) {
    let (row, breaks, weighs) = (f.of.row(), f.of.breaks(), f.of.weighs());
    let count = shown(f.lost);
    let runs = row.flow.is_some();
    // What hangs in the air by itself does so, every grain.
    let hangs = f.how == How::Raised && row.airs.is_some();
    // What is light is thrown further, and the air has it sooner.
    let speed = f.speed * weighs.clamp(0.3, 3.).powf(-0.25);
    // Iron and gold ring: next to nothing comes off them but what the blow filed off.
    let count = if breaks == Breaks::Rings && f.how == How::Broken { count.div_ceil(3) } else { count };
    let spread = 0.03 + 0.0009 * count as f32;
    // The dust in it. What runs, tears or rings has none.
    let dust = if runs { 0. } else { f.of.ring().grit } * if calm { 0.5 } else { 1. };
    let mut left = count;
    while left > 0 {
        let mut span = |a: f32, b: f32| a + (b - a) * roll();
        let a = if n < EVERY_WAY - 0.5 { n + span(-0.75, 0.75) } else { span(-PI, PI) };
        let (s, u) = (speed * span(0.3, 1.15), f.up * span(0.4, 1.25));
        let v = [a.cos() * s, a.sin() * s, u];
        let from = [at[0] + span(-spread, spread), at[1] + span(-spread, spread), at[2] + span(-spread, spread).abs()];
        let shade = if breaks == Breaks::Shatters { span(0.95, 1.5) } else { span(0.78, 1.15) };
        let rgb = f.rgb.map(|c| (c as f32 * shade).min(255.) as u8);
        let birth = |at: V3, kind: Kind, heat: f32, life: f32, k: f32| Birth { at, v: v.map(|v| v * k), rgb, kind, heat, life };
        let one = if f.how == How::Glowing { birth(from, Kind::Spark, 1., span(0.4, 1.), 1.) }
            else if hangs { birth(from, Kind::Smoke, 0., span(1.2, 2.6), 1.) }
            // Drops are gone when they have landed: what stays wet is a pool, and the rules' own.
            else if runs { birth(from, if sears(f.of) { Kind::Spark } else { Kind::Crumb }, 1., span(0.45, 0.85), 1.) }
            else if f.how == How::Raised && span(0., 1.) < 0.7 { if span(0., 1.) > dust.max(0.25) { left -= 1; continue; } birth(from, Kind::Smoke, 0., span(0.8, 1.7), 0.6) }
            else if weighs < FLOATS { birth(from, Kind::Spark, 0., span(1.6, 3.2), 1.) }
            else { birth(from, Kind::Crumb, 0., span(2.5, 5.), 1.) };
        // A splinter flies in one piece, along the way it was torn.
        let of = if one.kind == Kind::Crumb && !runs { long(f.of).min(left) } else { 1 };
        let (b, up) = (a + span(-0.9, 0.9), span(-0.5, 0.5));
        for k in 0..of { let d = k as f32 * GRAIN * 0.5; out.push(Birth { at: [from[0] + b.cos() * d, from[1] + b.sin() * d, (from[2] + up * d).max(at[2] - 0.02)], ..one }); }
        if one.kind == Kind::Crumb && !runs && f.how == How::Broken && span(0., 1.) < dust * 0.3 { out.push(birth(from, Kind::Smoke, 0., span(0.6, 1.4), 0.35)); }
        left -= of;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn off(of: Stuff, lost: u32, how: How, n: f32) -> Vec<Birth> {
        let (mut seed, mut out) = (1u32, vec![]);
        fly(&Flakes { of, rgb: [90, 80, 70], lost, speed: 2., up: 1., how }, n, [0.; 3], false, &mut || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f32 / 16_777_216. }, &mut out);
        out
    }
    /// Every stuff there is, and so the next one too, flies somehow, and never without end.
    #[test]
    fn every_stuff_flies() {
        for s in Stuff::ALL { for how in [How::Broken, How::Raised, How::Glowing] {
            let n = off(s, 300, how, EVERY_WAY).len();
            assert!(n > 10, "{s:?} {how:?} {n}");
            assert!(off(s, 16000, how, EVERY_WAY).len() <= MOST as usize * 3 / 2, "{s:?}");
        } }
    }
    #[test]
    fn wood_tears_and_stone_crumbles() {
        assert!(long(Stuff::Wood) > long(Stuff::Bone) && long(Stuff::Bone) > long(Stuff::Stone));
        assert_eq!(long(Stuff::Stone), 1);
        let kinds = |s| off(s, 40, How::Broken, 0.).iter().map(|b| b.kind).collect::<Vec<_>>();
        assert!(kinds(Stuff::Leaf).iter().all(|k| *k == Kind::Spark), "it sinks");
        assert!(kinds(Stuff::Blood).iter().all(|k| *k == Kind::Crumb), "drops, and no dust");
    }
    /// Smoke is nothing but smoke, and all of it; and steam does not come down as rain.
    #[test]
    fn what_hangs_in_the_air_goes_there() {
        for s in [Stuff::Ash, Stuff::Water] { let all = off(s, 40, How::Raised, EVERY_WAY); assert!(all.len() == 40 && all.iter().all(|b| b.kind == Kind::Smoke), "{s:?}"); }
    }
    /// Light is of grains that burn, more of more; a chip knocked off gives none, however large.
    #[test]
    fn only_what_flies_off_alight_gives_light() {
        let of = |of, lost, how| light(&Flakes { of, rgb: gem_core::flakes::colour(of), lost, speed: 2., up: 1., how });
        for s in Stuff::ALL { for how in [How::Broken, How::Raised] { assert!(of(s, 400, how).is_none(), "{s:?}"); } }
        let [few, some, many] = [2, 24, 300].map(|n| of(Stuff::Iron, n, How::Glowing));
        assert!(few.is_none() && of(Stuff::Ash, 8, How::Glowing).is_none(), "neither two sparks nor a fuse light a room");
        let ((r, c, _), (far, bright, _)) = (some.unwrap(), many.unwrap());
        assert!(far > r && bright[0] > c[0] && c[0] > c[1] && c[1] > c[2], "{c:?} {bright:?}");
        assert!(of(Stuff::Ash, 24, How::Glowing).unwrap().0 > r * 1.5, "a shot lights more than a knock on iron");
        let ether = of(Stuff::Ether, 24, How::Glowing).unwrap().1;
        assert!(ether[2] / ether[0] > c[2] / c[0] * 2., "a shot out of the purse is not of fire: {ether:?}");
    }
    /// Back towards whoever struck, not into the wall.
    #[test]
    fn it_goes_the_way_it_was_struck() {
        let all = off(Stuff::Stone, 200, How::Broken, 0.);
        assert!(all.iter().all(|b| b.v[0] > 0.));
    }
}
