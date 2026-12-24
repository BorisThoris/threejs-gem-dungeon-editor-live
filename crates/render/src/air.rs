//! Light seen in the air: what the air takes from each lamp on its way (`gem_core::lightway`) is drawn where it was taken. Two draws
//! into a small picture of their own, one that lays it over the scene, and one for the specks. The numbers are in `air.wgsl`.

use crate::gpu::{Gpu, Targets};
use wgpu::*;

/// Pixels of the scene to one of the air's, each way. The shader has the same.
pub const COARSE: u32 = 2;
/// How many specks are asked whether they are there.
const SPECKS: u32 = 3000;

pub struct Pipes { pub veil: RenderPipeline, pub lamp: RenderPipeline, pub lay: RenderPipeline, pub speck: RenderPipeline }

/// How much of it is drawn. For timing, GEM_AIR=off, flow or motes chooses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Much { Off, Flow, Motes }
pub fn much() -> Much {
    #[cfg(not(target_arch = "wasm32"))]
    match std::env::var("GEM_AIR").as_deref() { Ok("off") => return Much::Off, Ok("flow") => return Much::Flow, _ => {} }
    Much::Motes
}

/// The picture of the air, from the same lamps the light pass has had. `through`: what draws them, by how the
/// floor's heights are written. Returns how many draws it took.
pub fn gather(e: &mut CommandEncoder, g: &Gpu, t: &Targets, through: &RenderPipeline, lamps: BufferSlice, n: u32) -> u32 {
    let into = RenderPassColorAttachment { view: &t.air, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store } };
    let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("air"), color_attachments: &[Some(into)], ..Default::default() });
    p.set_bind_group(0, &g.common, &[]);
    p.set_bind_group(1, &t.to_light, &[]);
    p.set_pipeline(&g.pipes.air.veil);
    p.draw(0..6, 0..1);
    if n == 0 { return 1; }
    p.set_pipeline(through);
    p.set_vertex_buffer(0, lamps);
    p.draw(0..6, 0..n);
    2
}
/// Over the finished scene, before anything that glows or is held.
pub fn lay(p: &mut RenderPass, g: &Gpu, t: &Targets, much: Much) -> u32 {
    p.set_bind_group(1, &t.to_lay, &[]);
    p.set_pipeline(&g.pipes.air.lay);
    p.draw(0..6, 0..1);
    let specks = much == Much::Motes;
    if specks { p.set_pipeline(&g.pipes.air.speck); p.draw(0..6, 0..SPECKS); }
    p.set_bind_group(1, &t.to_compose, &[]);
    1 + specks as u32
}

#[cfg(test)]
mod tests {
    /// Said twice, here and in the shader.
    #[test]
    fn the_shader_has_the_same_size() { assert!(include_str!("shaders/air.wgsl").contains(&format!("const COARSE: i32 = {};", super::COARSE))); }
}
