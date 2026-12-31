//! The load lens: what is asked of the matter round the eye, eighth of a tile by eighth, as a picture that the lens's own program
//! looks up for each pixel. `gem_core::borne` is who knows; nothing here works anything out. There is none of it while the lens is off.

use crate::gpu::{Gpu, texture};
use crate::lens::ramp;
use gem_core::World;
use gem_core::borne::Borne;
use gem_matter::V;
use wgpu::*;

/// So many cells to a tile; how many there are each way, and upwards. The picture goes round: a cell keeps its place in it wherever the eye goes.
const CELLS: i32 = 8;
const WIDE: i32 = 32 * CELLS;
const TALL: i32 = 8 * CELLS;
/// So many layers lie side by side in the picture, and so many are looked at in a frame.
const ACROSS: i32 = 8;
const EACH: i32 = 4;
/// What the last number of a texel says: nobody has looked yet, nobody works it out, or the colour holds.
const UNSEEN: u8 = 0;
const NOBODY: u8 = 128;
const ASKED: u8 = 255;

pub struct Loads { borne: Borne, picture: Texture, texels: Vec<[u8; 4]>, /// The colour of each hundredth, from nothing to all it bears.
    ramp: Vec<[u8; 4]>, /// Which layer comes next, and of what the lowest corner is, in cells.
    next: i32, from: [i32; 3] }
impl Loads {
    pub fn new(g: &Gpu) -> Loads {
        let picture = texture(&g.device, "loads", (WIDE * ACROSS) as u32, (WIDE * (TALL / ACROSS)) as u32, TextureFormat::Rgba8UnormSrgb, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
        let ramp = (0..=100).map(|k| { let [r, g, b] = ramp(k as f32 / 100.); [r, g, b, ASKED] }).collect();
        Loads { borne: Borne::default(), picture, texels: vec![[0, 0, 0, UNSEEN]; (WIDE * WIDE) as usize], ramp, next: 0, from: [0; 3] }
    }
    pub fn view(&self) -> TextureView { self.picture.create_view(&TextureViewDescriptor::default()) }
    /// Looks at some of it again, and at all of it four times a second.
    pub fn frame(&mut self, g: &Gpu, w: &World, eye: [f32; 3]) {
        if self.next == 0 {
            self.from = [eye[0].floor() as i32 * CELLS - WIDE / 2, eye[1].floor() as i32 * CELLS - WIDE / 2, eye[2].floor() as i32 * CELLS - 2 * CELLS];
            self.borne.look(w, (eye[0], eye[1]), (WIDE / CELLS / 2 + 1) as f32);
        }
        for _ in 0..EACH {
            let z = self.from[2] + self.next;
            self.texels.fill([0, 0, 0, NOBODY]);
            let (low, high) = ((z - 1) as f32 / CELLS as f32, (z + 2) as f32 / CELLS as f32);
            for v in 0..WIDE / CELLS { for u in 0..WIDE / CELLS {
                let from = [self.from[0] + u * CELLS, self.from[1] + v * CELLS];
                if self.borne.silent(w, (from[0].div_euclid(CELLS), from[1].div_euclid(CELLS)), low, high) { continue; }
                for y in from[1]..from[1] + CELLS { for x in from[0]..from[0] + CELLS {
                    if let Some(k) = self.asked(w, [x, y, z]) { self.texels[(y.rem_euclid(WIDE) * WIDE + x.rem_euclid(WIDE)) as usize] = self.ramp[(k.clamp(0., 1.) * 100.) as usize]; }
                } }
            } }
            let layer = z.rem_euclid(TALL);
            g.queue.write_texture(TexelCopyTextureInfo { origin: Origin3d { x: (layer % ACROSS * WIDE) as u32, y: (layer / ACROSS * WIDE) as u32, z: 0 }, ..self.picture.as_image_copy() }, bytemuck::cast_slice(&self.texels),
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(WIDE as u32 * 4), rows_per_image: None }, Extent3d { width: WIDE as u32, height: WIDE as u32, depth_or_array_layers: 1 });
            self.next = (self.next + 1) % TALL;
        }
    }
    /// A cell has what is in its middle, or else what reaches into it: a joist is no thicker than one, and a roof begins between two.
    fn asked(&self, w: &World, cell: [i32; 3]) -> Option<f32> {
        const OFF: f32 = 0.42;
        let at = |d: [f32; 3]| V((cell[0] as f32 + 0.5 + d[0]) / CELLS as f32, (cell[1] as f32 + 0.5 + d[1]) / CELLS as f32, (cell[2] as f32 + 0.5 + d[2]) / CELLS as f32);
        [[0., 0., 0.], [0., 0., OFF], [0., 0., -OFF], [OFF, 0., 0.], [-OFF, 0., 0.], [0., OFF, 0.], [0., -OFF, 0.]].into_iter().find_map(|d| self.borne.at(w, at(d)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The program that looks it up counts as this does.
    #[test]
    fn the_load_picture_is_read_as_it_is_written() {
        let text = include_str!("shaders/loads.wgsl");
        for (name, n) in [("CELLS_EACH", CELLS), ("WIDE", WIDE), ("TALL", TALL), ("ACROSS", ACROSS)] { assert!(text.contains(&format!("const {name}: i32 = {n};")), "{name}"); }
    }
}
