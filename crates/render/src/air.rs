//! Light seen in the air: what the air takes from each lamp on its way (`gem_core::lightway`) is drawn where it was taken. Two draws
//! into a small picture of their own, one that lays it over the scene, and one for the specks. The numbers are in `air.wgsl`.

use crate::gpu::{DEPTH, Gpu, Targets, adding, lamps};
use std::cell::OnceCell;
use wgpu::*;

/// Pixels of the scene to one of the air's, each way. The shader has the same.
pub const COARSE: u32 = 2;
/// How many specks are asked whether they are there.
const SPECKS: u32 = 3000;

/// What hides, the lamps, what lays both over the scene, and the specks. Not for the first picture, which they would keep back by half
/// a second on a tablet, but one a frame after it (`Renderer::prepare`), and then the air fades in.
#[derive(Default)]
pub struct Pipes { made: [OnceCell<RenderPipeline>; 4], module: OnceCell<ShaderModule> }
impl Pipes {
    pub fn all(&self) -> Option<[&RenderPipeline; 4]> { let [a, b, c, d] = self.made.each_ref().map(OnceCell::get); Some([a?, b?, c?, d?]) }
    pub fn one_more(&self, d: &Device, layout: &PipelineLayout, hdr: TextureFormat, module: impl Fn(&Device) -> ShaderModule) -> bool {
        let Some(k) = self.made.iter().position(|p| p.get().is_none()) else { return false };
        let m = self.module.get_or_init(|| module(d));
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

/// How much of it is drawn. For timing, GEM_AIR=off, flow or motes chooses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Much { Off, Flow, Motes }
pub fn much() -> Much {
    #[cfg(not(target_arch = "wasm32"))]
    match std::env::var("GEM_AIR").as_deref() { Ok("off") => return Much::Off, Ok("flow") => return Much::Flow, _ => {} }
    Much::Motes
}

/// The picture of the air, so much of it as `share` says, from the same lamps the light pass has had. `through`: what draws them, by how
/// the floor's heights are written. Returns how many draws it took.
pub fn gather(e: &mut CommandEncoder, g: &Gpu, t: &Targets, [veil, through]: [&RenderPipeline; 2], share: f32, lamps: BufferSlice, n: u32) -> u32 {
    let into = RenderPassColorAttachment { view: &t.air, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store } };
    let mut p = e.begin_render_pass(&RenderPassDescriptor { label: Some("air"), color_attachments: &[Some(into)], ..Default::default() });
    p.set_bind_group(0, &g.common, &[]);
    p.set_bind_group(1, &t.to_light, &[]);
    let s = share as f64;
    p.set_blend_constant(Color { r: s, g: s, b: s, a: s });
    p.set_pipeline(veil);
    p.draw(0..6, 0..1);
    if n == 0 { return 1; }
    p.set_pipeline(through);
    p.set_vertex_buffer(0, lamps);
    p.draw(0..6, 0..n);
    2
}
/// Over the finished scene, before anything that glows or is held.
pub fn lay(p: &mut RenderPass, t: &Targets, [lay, speck]: [&RenderPipeline; 2], much: Much) -> u32 {
    p.set_bind_group(1, &t.to_lay, &[]);
    p.set_pipeline(lay);
    p.draw(0..6, 0..1);
    let specks = much == Much::Motes;
    if specks { p.set_pipeline(speck); p.draw(0..6, 0..SPECKS); }
    p.set_bind_group(1, &t.to_compose, &[]);
    1 + specks as u32
}

#[cfg(test)]
mod tests {
    /// Said twice, here and in the shader.
    #[test]
    fn the_shader_has_the_same_size() { assert!(include_str!("shaders/air.wgsl").contains(&format!("const COARSE: i32 = {};", super::COARSE))); }
}
