//! Smoke that has just come out, as the rules have it (`gem_core::billows`): one mark to a billow, which `fx.wgsl` looks through. The
//! light on it is that of the lamps there are, as much of it as gets there.

use crate::camera::Camera;
use crate::fx::{LIT, Mark, mark};
use crate::scene::Glow;
use gem_core::{World, smoke::airs, tuning::{DT, billows::PARTS}};
use gem_matter::V;

/// Further off than this it is not drawn; and so many of the lamps are asked for each, the strongest there.
const SEEN: f32 = 34.;
const LAMPS: usize = 4;
/// What a cloud gives back of the light on it, against the colour its stuff has in the bank, which is that of thin smoke.
const GIVES: f32 = 1.5;
const PALE: f32 = 0.4;
/// Its least, where no lamp gets to it: a little of the eye's own.
const LEAST: f32 = 0.012;

pub fn draw(w: &World, glows: &[Glow], cam: &Camera, alpha: f32, out: &mut Vec<Mark>) {
    let eye = V(cam.eye[0], cam.eye[1], cam.eye[2]);
    let linear = |c: u8| (c as f32 / 255.).powf(2.2);
    let first = out.len();
    for b in w.billows() {
        let at = b.at + b.v * (DT * alpha);
        if (at - eye).len() > SEEN || !cam.sees([at.0, at.1, at.2], b.r * 1.25) { continue; }
        let mut near: Vec<(f32, V, [f32; 3])> = glows.iter().filter_map(|g| {
            let to = V(g.at[0], g.at[1], g.at[2]) - at;
            let k = to.dot(to) / (g.at[3] * g.at[3]);
            // As the light in the air falls off: `lamp` in air.wgsl.
            (k < 1.).then(|| { let much = (1. - k) * (1. - k) / (1. + 2.5 * k); (much * (g.color[0] + g.color[1] + g.color[2]), to, [g.color[0] * much, g.color[1] * much, g.color[2] * much]) })
        }).collect();
        near.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let (mut light, mut way) = ([LEAST; 3], V(0., 0., 0.02));
        for (much, to, c) in near.into_iter().take(LAMPS) {
            let gets = w.light_between(at, at + to);
            let far = to.len().max(0.1);
            for i in 0..3 { light[i] += c[i] * gets[i] / (0.6 + 0.6 * far * far); }
            way = way + to * (much * gets[1] / far);
        }
        let way = way * (1. / way.len().max(1e-4));
        let own = airs(b.kind as usize).rgb;
        // It gives all colours back alike, more than a wall does: so it is the greyest thing in a lantern's light.
        let even = (light[0] + light[1] + light[2]) / 3.;
        let c: [f32; 3] = std::array::from_fn(|i| (light[i] + (even - light[i]) * PALE) * linear(own[i]) * GIVES);
        let top = c[0].max(c[1]).max(c[2]).max(1e-5);
        let rgb = c.map(|v| ((v / top).powf(1. / 2.2) * 255.) as u8);
        // Gain goes in sixteenths, so what is dark goes into the colour.
        let gain = top.clamp(1. / 4., 15.);
        let rgb = if top < gain { rgb.map(|v| ((v as f32) * (top / gain).powf(1. / 2.2)) as u8) } else { rgb };
        out.push(mark(11, [at.0, at.1, at.2], [b.r * 1.25; 2], [b.r, b.takes(), way.1.atan2(way.0), way.2 + 2. + 4. * b.one as f32], rgb, gain, 1., 0));
    }
    // The furthest first.
    out[first..].sort_unstable_by(|a, b| { let far = |m: &Mark| (V(m.pos[0], m.pos[1], m.pos[2]) - eye).len(); far(b).total_cmp(&far(a)) });
}

/// A wisp that is too little for the rules to know of: breath in the cold, dust off a door, what a flame gives off. It is looked through
/// like any other, and hides `much` in its middle. It is lit from above, as strongly as what lies behind it.
pub fn wisp(at: [f32; 3], r: f32, much: f32, far: f32, seed: f32, rgb: [u8; 3]) -> Mark {
    // Whoever stands in smoke parts it, and nobody parts a wisp.
    let t = ((far - PARTS.0) / (PARTS.1 - PARTS.0)).clamp(0.2, 1.);
    let takes = -(1. - much.clamp(0., 0.95)).ln() * 0.75 / (r * t * t * (3. - 2. * t));
    mark(11, at, [r * 1.25; 2], [r, takes, 0., 2.95 + 4. * (seed * 60.).floor()], rgb, 1.5, 1., LIT)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shader_parts_it_as_the_rules_do() {
        let p = gem_core::tuning::billows::PARTS;
        assert!(include_str!("shaders/fx.wgsl").contains(&format!("const PARTS: vec2f = vec2f({:?}, {:?});", p.0, p.1)));
    }
}
