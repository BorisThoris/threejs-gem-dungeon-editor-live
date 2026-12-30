//! Light seen in the air: what the air takes from each lamp on its way (`gem_core::lightway`) is drawn where it was taken. Two draws
//! into a small picture of their own, one that lays it over the scene, and one for the specks. The numbers are in `air.wgsl`.

use crate::gpu::{DEPTH, Gpu, Targets, adding, lamps};
use std::cell::OnceCell;
use wgpu::*;

/// The game's pixels to one of the air's, each way, however fine the scene is (`Way::sizes`).
pub const COARSE: u32 = 2;
/// How many specks are asked whether they are there: so many tiles of the air about the eye, and so many places in each.
const SPECKS: u32 = 9 * 9 * 3 * 12;

/// What hides, the lamps, what lays both over the scene, and the specks. Not for the first picture, which they would keep back by half
/// a second on a tablet, but one a frame after it (`Renderer::prepare`), and then the air fades in.
#[derive(Default)]
pub struct Pipes { made: [OnceCell<RenderPipeline>; 4] }
impl Pipes {
    pub fn all(&self) -> Option<[&RenderPipeline; 4]> { let [a, b, c, d] = self.made.each_ref().map(OnceCell::get); Some([a?, b?, c?, d?]) }
    pub fn one_more(&self, d: &Device, layout: &PipelineLayout, hdr: TextureFormat, m: &ShaderModule) -> bool {
        let Some(k) = self.made.iter().position(|p| p.get().is_none()) else { return false };
        let whole = |name, entries, blend, depth: bool| adding(d, layout, name, entries, m, hdr, (0, &[]), blend, depth.then(|| DepthStencilState { format: DEPTH, depth_write_enabled: Some(false), depth_compare: Some(CompareFunction::Less), stencil: StencilState::default(), bias: DepthBiasState::default() }));
        use BlendFactor::*;
        self.made[k].get_or_init(|| match k {
            0 => whole("air veil", ["vs", "veil"], (Constant, Zero), false),
            1 => lamps(d, layout, "air lamp", m, hdr),
            2 => whole("air lay", ["vs_lay", "lay"], (One, OneMinusSrcAlpha), true),
            _ => whole("air speck", ["vs_speck", "speck"], (One, One), true),
        });
        true
    }
}
/// Seconds until all of the air is seen, once it can be drawn.
pub const COMES: f32 = 0.6;

/// By so much light from the sky, half the sun's and all of what comes from everywhere, a lamp in the air begins to be lost in the day,
/// and by so much it is.
const DAY: (f32, f32) = (0.1, 0.28);
/// How much of a lamp's light one still sees in the air under a sky that gives so much itself: 1 at night, nothing at noon even under
/// clouds. `lamp` in the shader has the same.
pub fn glimmers(fill: [f32; 3], light: [f32; 3]) -> f32 {
    let luma = |c: [f32; 3]| c[0] * 0.2627 + c[1] * 0.678 + c[2] * 0.0593;
    let k = ((luma(fill) + luma(light) * 0.5 - DAY.0) / (DAY.1 - DAY.0)).clamp(0., 1.);
    1. - k * k * (3. - 2. * k)
}

/// What of it is drawn this frame. Each fades to nothing by itself before it is left out, so nobody sees it come or go.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Wants { /// What hides: only where there is smoke or mist.
    pub veil: bool, /// The lamps' light in it.
    pub lamps: bool, /// And so many specks.
    pub specks: u32 }
impl Wants {
    /// `left`: `glimmers`. `motes`: how much of the specks a device is given, which goes slowly from 0 to 1 and back.
    pub fn of(hides: bool, left: f32, motes: f32) -> Wants {
        let w = Wants { veil: hides, lamps: left > 0., specks: if left > 0. { (SPECKS as f32 * motes) as u32 } else { 0 } };
        // For timing, GEM_AIR=off or flow leaves out all of it, or the specks.
        #[cfg(not(target_arch = "wasm32"))]
        match std::env::var("GEM_AIR").as_deref() { Ok("off") => return Wants::default(), Ok("flow") => return Wants { specks: 0, ..w }, _ => {} }
        w
    }
    pub fn any(self) -> bool { self.veil || self.lamps }
}

/// The picture of the air, so much of it as `share` says, from the same lamps the light pass has had. `through`: what draws them, by how
/// the floor's heights are written. Returns how many draws it took.
pub fn gather(e: &mut CommandEncoder, g: &Gpu, t: &Targets, [veil, through]: [&RenderPipeline; 2], share: f32, lamps: BufferSlice, n: u32, wants: Wants, only: impl Fn(&mut RenderPass)) -> u32 {
    let into = RenderPassColorAttachment { view: &t.air, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store } };
    let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("air"), color_attachments: &[Some(into)], ..Default::default() });
    p.set_bind_group(0, &g.common, &[]);
    p.set_bind_group(1, &t.to_light, &[]);
    only(&mut p);
    let s = share as f64;
    p.set_blend_constant(Color { r: s, g: s, b: s, a: s });
    if wants.veil { p.set_pipeline(veil); p.draw(0..6, 0..1); }
    if n == 0 || !wants.lamps { return wants.veil as u32; }
    p.set_pipeline(through);
    p.set_vertex_buffer(0, lamps);
    p.draw(0..6, 0..n);
    1 + wants.veil as u32
}
/// Over the finished scene, before anything that glows or is held.
pub fn lay(p: &mut RenderPass, t: &Targets, [lay, speck]: [&RenderPipeline; 2], wants: Wants) -> u32 {
    p.set_bind_group(1, &t.to_lay, &[]);
    p.set_pipeline(lay);
    p.draw(0..6, 0..1);
    let specks = wants.specks > 0;
    if specks { p.set_pipeline(speck); p.draw(0..6, 0..wants.specks); }
    p.set_bind_group(1, &t.to_compose, &[]);
    1 + specks as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Said twice, here and in the shader.
    #[test]
    fn the_shader_has_the_same_numbers() {
        let text = include_str!("shaders/air.wgsl");
        for line in [format!("const DAY: vec2f = vec2f({:?}, {:?});", DAY.0, DAY.1), format!("const EYE: f32 = {:?};", gem_core::tuning::EYE_H), format!("const GUSTS: f32 = {:?};", gem_core::tuning::sky::GUSTS)] { assert!(text.contains(&line), "{line}"); }
    }
    #[test]
    fn every_place_a_speck_may_hang_in_is_asked() {
        let said = |from: &str| -> u32 { include_str!("shaders/air.wgsl").split_once(from).expect(from).1.split_once(';').unwrap().0.trim_end_matches(')').split(',').map(|v| v.trim().parse::<u32>().unwrap()).product() };
        assert_eq!(said("const ABOUT: vec3i = vec3i(") * said("const PLACES: i32 = "), SPECKS);
    }
    /// Steam whose grain was nothing just there was mixed as nothing over nothing, and the bloom made the whole sky of a room black of it.
    #[test]
    fn whatever_hangs_in_the_air_is_mixed_in_without_dividing_by_nothing() {
        use naga::{BinaryOperator, Expression, Literal, MathFunction};
        let module = naga::front::wgsl::parse_str(concat!(include_str!("shaders/common.wgsl"), "\n", include_str!("shaders/high_floor.wgsl"), "\n", include_str!("shaders/reach.wgsl"), "\n", include_str!("shaders/air.wgsl"))).unwrap();
        for name in ["mixed", "air_at", "gas_at", "smoke_at", "smoke_in"] {
            let of = &module.functions.iter().find(|(_, f)| f.name.as_deref() == Some(name)).unwrap_or_else(|| panic!("no {name}")).1.expressions;
            // One number for all four of a vector is that number.
            let more = |mut e| { while let Expression::Splat { value, .. } = of[e] { e = value; } matches!(of[e], Expression::Literal(Literal::F32(v)) if v > 0.) };
            for (_, e) in of.iter() {
                let Expression::Binary { op: BinaryOperator::Divide, right, .. } = *e else { continue };
                let mut by = right;
                while let Expression::Splat { value, .. } = of[by] { by = value; }
                let safe = more(by) || matches!(of[by], Expression::Constant(_)) || matches!(of[by], Expression::Math { fun: MathFunction::Max, arg, arg1: Some(b), .. } if more(arg) || more(b));
                assert!(safe, "{name} divides by what can be nothing: {:?}", of[by]);
            }
        }
        // And whoever reads a pixel for its neighbours too takes none that is no number.
        for (text, reads) in [(include_str!("shaders/air.wgsl"), "textureLoad(t0"), (include_str!("shaders/bloom.wgsl"), "box4(at, ")] {
            for line in text.lines().filter(|l| l.contains(reads)) { assert!(line.contains("sound("), "{line}"); }
        }
    }
    /// Light in the air goes with the morning and comes with the evening, a little at a time, and by day it costs nothing.
    #[test]
    fn by_day_a_lamp_is_not_seen_in_the_air_and_it_fades_before_it_is_left_out() {
        let left = |m: u32, cloud: f32| { let d = crate::sky::day((m % 1440) as f32 / 60., cloud, 0.5); glimmers(d.fill, d.light) };
        for cloud in [0., 0.5, 1.] {
            println!("cloud {cloud}: {:?}", (0..24).map(|h| (left(h * 60, cloud) * 100.) as u32).collect::<Vec<_>>());
            assert!(left(0, cloud) > 0.8 && left(720, cloud) == 0., "under clouds of {cloud}");
            for m in 0..1440 { assert!((left(m, cloud) - left(m + 1, cloud)).abs() < 0.2, "a jump {m} minutes into the day"); }
        }
        assert_eq!(Wants::of(false, 0., 1.), Wants::default());
        assert!(Wants::of(true, 0., 0.).veil, "whatever the device, what hides is drawn");
    }
}
