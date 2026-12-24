//! Light seen in the air: what the air takes from each lamp on its way (`gem_core::lightway`) is drawn where it was taken. Two draws
//! into a small picture of their own, one that lays it over the scene, and one for the specks. The numbers are in `air.wgsl`.

use crate::gpu::{Gpu, Targets};
use wgpu::*;

/// Pixels of the scene to one of the air's, each way. The shader has the same.
pub const COARSE: u32 = 2;
/// How many specks are asked whether they are there.
const SPECKS: u32 = 3000;

pub struct Pipes { pub veil: RenderPipeline, pub lamp: RenderPipeline, pub lay: RenderPipeline, pub speck: RenderPipeline }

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

/// The picture of the air, from the same lamps the light pass has had. `through`: what draws them, by how the
/// floor's heights are written. Returns how many draws it took.
pub fn gather(e: &mut CommandEncoder, g: &Gpu, t: &Targets, through: &RenderPipeline, lamps: BufferSlice, n: u32, wants: Wants) -> u32 {
    let into = RenderPassColorAttachment { view: &t.air, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store } };
    let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("air"), color_attachments: &[Some(into)], ..Default::default() });
    p.set_bind_group(0, &g.common, &[]);
    p.set_bind_group(1, &t.to_light, &[]);
    if wants.veil { p.set_pipeline(&g.pipes.air.veil); p.draw(0..6, 0..1); }
    if n == 0 || !wants.lamps { return wants.veil as u32; }
    p.set_pipeline(through);
    p.set_vertex_buffer(0, lamps);
    p.draw(0..6, 0..n);
    1 + wants.veil as u32
}
/// Over the finished scene, before anything that glows or is held.
pub fn lay(p: &mut RenderPass, g: &Gpu, t: &Targets, wants: Wants) -> u32 {
    p.set_bind_group(1, &t.to_lay, &[]);
    p.set_pipeline(&g.pipes.air.lay);
    p.draw(0..6, 0..1);
    let specks = wants.specks > 0;
    if specks { p.set_pipeline(&g.pipes.air.speck); p.draw(0..6, 0..wants.specks); }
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
        for line in [format!("const COARSE: i32 = {COARSE};"), format!("const DAY: vec2f = vec2f({:?}, {:?});", DAY.0, DAY.1)] { assert!(text.contains(&line), "{line}"); }
    }
    /// Light in the air goes with the morning and comes with the evening, a little at a time, and by day it costs nothing.
    #[test]
    fn by_day_a_lamp_is_not_seen_in_the_air_and_it_fades_before_it_is_left_out() {
        let left = |m: u32, cloud: f32| { let d = crate::sky::day((m % 1440) as f32 / 60., cloud); glimmers(d.fill, d.light) };
        for cloud in [0., 0.5, 1.] {
            println!("cloud {cloud}: {:?}", (0..24).map(|h| (left(h * 60, cloud) * 100.) as u32).collect::<Vec<_>>());
            assert!(left(0, cloud) > 0.8 && left(720, cloud) == 0., "under clouds of {cloud}");
            for m in 0..1440 { assert!((left(m, cloud) - left(m + 1, cloud)).abs() < 0.2, "a jump {m} minutes into the day"); }
        }
        assert_eq!(Wants::of(false, 0., 1.), Wants::default());
        assert!(Wants::of(true, 0., 0.).veil, "whatever the device, what hides is drawn");
    }
}
