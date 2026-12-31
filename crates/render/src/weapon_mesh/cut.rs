//! A weapon that is cut as fine as its grains lie stays on the card so. What goes there in a picture are the few corners of its faces as they
//! were made, where they are now, and `weapon_mesh.wgsl` puts every fine corner between the three of its own face.

use super::{Grown, Line, Strike, Vertex, vector};
use crate::camera::Camera;
use crate::gpu::{Gpu, Late, vertices};
use crate::grains::{WIDE, changed, put_box};
use gem_core::tuning::contact::END;
use gem_matter::V;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use wgpu::{BindGroup, BindGroupDescriptor, BindGroupEntry, BindingResource, Buffer, BufferDescriptor, BufferUsages, Device, IndexFormat, RenderPass, Texture, TextureFormat, TextureUsages};

/// So many texels say how the blade of a weapon is longer and what it strikes, before those of its corners: `HEAD` in the shader.
pub(super) const HEAD: usize = 6;
/// So many cut weapons stay on the card, though they are not seen now.
const KEPT: usize = 6;
/// The depth of a corner that lies between others. No real one is less than nothing.
const BETWEEN: f32 = -1.;

/// The fine corners of a weapon. `at` of each is the first corner of its face, and how near it is to that and to the next. `order`: which
/// corners its faces have, three by three, and `ends`: where in that each of the faces it was cut from ends.
pub(crate) struct Fine { id: u64, corners: Vec<Vertex>, order: Vec<u32>, ends: Vec<u32> }

impl Fine {
    pub(super) fn new() -> Fine {
        thread_local! { static MADE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
        Fine { id: MADE.replace(MADE.get() + 1), corners: vec![], order: vec![], ends: vec![] }
    }
    /// The next face, by how near each of its corners is to those it was cut from. A corner that comes again is kept once.
    pub(super) fn face(&mut self, of: impl Iterator<Item = ([f32; 3], [f32; 3], [f32; 4])>) {
        let (first, from) = (self.ends.len() * 3, self.corners.len());
        for (share, local, color) in of {
            let at = [first as f32, share[0], share[1]];
            let i = self.corners[from..].iter().position(|v| v.at == at).map_or(self.corners.len(), |i| from + i);
            if i == self.corners.len() { self.corners.push(Vertex { at, normal: [0.; 3], local, color, depth: BETWEEN }); }
            self.order.push(i as u32);
        }
        self.ends.push(self.order.len() as u32);
    }
    fn faces(&self) -> impl Iterator<Item = Range<usize>> { self.ends.iter().scan(0, |from, &end| Some(std::mem::replace(from, end as usize)..end as usize)) }
}

/// One weapon in this picture. `from`: where its corners begin in `Cuts::big`.
struct Cut { fine: Rc<Fine>, from: usize, grown: Option<Grown>, line: Option<Line> }

/// The corners of the arms, each of them once. They are bent anew in every picture, but which corners their faces share stays as it is for as
/// long as the same is drawn. `first`: where in the whole list each was found first, and `order`: which of them comes in its place there.
#[derive(Default)]
struct Shared { first: Vec<u32>, order: Vec<u32>, corners: Vec<Vertex> }

impl Shared {
    /// Takes the corners of this picture, and says whether `order` is another one than before.
    fn take(&mut self, all: &[Vertex]) -> bool {
        let bits = |v: &Vertex| -> [u32; size_of::<Vertex>() / 4] { bytemuck::cast(*v) };
        let anew = self.order.len() != all.len();
        if anew { self.first.clear(); self.order.clear(); }
        self.corners.clear();
        self.corners.extend(self.first.iter().map(|&i| all[i as usize]));
        if !anew && self.order.iter().zip(all).all(|(&i, v)| bits(&self.corners[i as usize]) == bits(v)) { return false; }
        // Two that only happened to lie in one place part here and are not put together again, or it would never come to rest.
        let mut met = HashMap::new();
        for (c, v) in all.iter().enumerate() {
            let was = if anew { u32::MAX } else { self.order[c] };
            if !anew && bits(&self.corners[was as usize]) == bits(v) { continue; }
            let own = *met.entry((was, bits(v))).or_insert_with(|| { self.first.push(c as u32); self.corners.push(*v); self.corners.len() as u32 - 1 });
            if anew { self.order.push(own); } else { self.order[c] = own; }
        }
        true
    }
}

/// All of them in this picture.
#[derive(Default)]
pub(crate) struct Cuts { all: Vec<Cut>, big: Vec<Vertex>, texels: Vec<[f32; 4]>, bases: Vec<u32>, arms: Shared, table: Option<Table> }

/// What of it lives on the card.
struct Table { posed: Texture, rows: u32, group: BindGroup, had: Vec<u8>, bases: Buffer, told: Vec<u32>, arms: Buffer, order: Buffer, wore: Vec<u8>, kept: Vec<(u64, Buffer, Buffer, u32)> }

fn indices(d: &Device, size: usize) -> Buffer {
    d.create_buffer(&BufferDescriptor { label: Some("order of corners"), size: size as u64, usage: BufferUsages::INDEX | BufferUsages::COPY_DST, mapped_at_creation: false })
}

/// A fine corner between those of its face.
fn between(face: &[Vertex], fine: &Vertex) -> Vertex {
    let [_, u, v] = fine.at;
    let of = |a: f32, b: f32, c: f32| a * u + b * v + c * (1. - u - v);
    let (a, b, c) = (face[0], face[1], face[2]);
    Vertex { at: std::array::from_fn(|i| of(a.at[i], b.at[i], c.at[i])), normal: std::array::from_fn(|i| of(a.normal[i], b.normal[i], c.normal[i])), depth: a.depth, ..*fine }
}

impl Cuts {
    pub(crate) fn clear(&mut self) { self.all.clear(); self.big.clear(); }
    pub(crate) fn len(&self) -> usize { self.all.len() }
    pub(super) fn push(&mut self, fine: Rc<Fine>, corners: impl Iterator<Item = Vertex>) {
        self.all.push(Cut { fine, from: self.big.len(), grown: None, line: None });
        self.big.extend(corners);
    }
    fn of(&self, k: usize) -> &[Vertex] { &self.big[self.all[k].from..self.all.get(k + 1).map_or(self.big.len(), |c| c.from)] }

    /// Those from `first` on are longer than they were made.
    pub(crate) fn grow(&mut self, first: usize, grown: Grown) { for c in &mut self.all[first..] { c.grown = Some(grown); } }
    /// Those from `first` on strike: see `Strike::sink`.
    pub(crate) fn sink(&mut self, first: usize, strike: Strike, cam: &Camera) {
        for k in first..self.all.len() {
            let (cut, big) = (&self.all[k], self.of(k));
            let now = |v: Vertex| cut.grown.map_or(v, |g| g.lays(v));
            let far = big.iter().map(|v| strike.rank(&now(*v))).fold(f32::MIN, f32::max) - END * strike.way.len();
            // Of what lies between them only the faces that reach so far have anything there.
            let mut end = (V::default(), 0.);
            for (face, fine) in big.chunks_exact(3).zip(cut.fine.faces()) {
                if !face.iter().any(|v| strike.rank(&now(*v)) >= far) { continue; }
                for &i in &cut.fine.order[fine] {
                    let v = now(between(face, &cut.fine.corners[i as usize]));
                    if strike.rank(&v) >= far { end = (end.0 + vector(v.at), end.1 + 1.); }
                }
            }
            self.all[k].line = (end.1 > 0.).then(|| strike.line(end.0 * (1. / end.1), cam));
        }
    }

    /// Sends what is not there yet, and the arms with it, which are bent anew in every picture.
    pub(crate) fn send(&mut self, gpu: &Gpu, arms: &[Vertex]) {
        if self.all.is_empty() && arms.is_empty() { return; }
        // The arms are no cut weapon, and begin nowhere.
        self.bases.clear();
        self.bases.push(0);
        self.texels.clear();
        for (k, c) in self.all.iter().enumerate() {
            self.bases.push(self.texels.len() as u32);
            let (V(ax, ay, az), V(wx, wy, wz), V(sx, sy, sz), V(bx, by, bz), much, long) = c.grown.map_or_else(Default::default, |g| (g.at, g.way, g.side, g.bent, g.by, g.long));
            let line = c.line.unwrap_or_default();
            let head: [[f32; 4]; HEAD] = [[ax, ay, az, much], [wx, wy, wz, long], [sx, sy, sz, if c.grown.is_some() { 1. } else { 0. }], [bx, by, bz, line.share],
                [line.hand.0, line.hand.1, line.hand.2, line.reach], [line.tip.0, line.tip.1, line.tip.2, 0.]];
            self.texels.extend(head);
            let big = &self.big[c.from..self.all.get(k + 1).map_or(self.big.len(), |c| c.from)];
            self.texels.extend(big.iter().flat_map(|v| [[v.at[0], v.at[1], v.at[2], v.depth], [v.normal[0], v.normal[1], v.normal[2], 0.]]));
        }
        let used = self.texels.len() * 16;
        self.texels.resize(self.texels.len().next_multiple_of(WIDE as usize).max(WIDE as usize), [0.; 4]);
        let (d, q, rows) = (&gpu.device, &gpu.queue, (self.texels.len() as u32 / WIDE).next_power_of_two().max(8));
        if self.table.as_ref().is_none_or(|t| t.rows < rows) {
            let posed = crate::gpu::texture(d, "posed corners", WIDE, rows, TextureFormat::Rgba32Float, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
            let group = d.create_bind_group(&BindGroupDescriptor { label: Some("posed corners"), layout: &gpu.corners, entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&posed.create_view(&Default::default())) }] });
            self.table = Some(match self.table.take() {
                Some(t) => Table { posed, rows, group, had: vec![], ..t },
                None => Table { posed, rows, group, had: vec![], bases: vertices(d, 64), told: vec![], arms: vertices(d, 1 << 19), order: indices(d, 1 << 17), wore: vec![], kept: vec![] },
            });
        }
        let t = self.table.as_mut().expect("made above");
        changed(bytemuck::cast_slice(&self.texels), used, &mut t.had, |at, size, bytes| put_box(q, &t.posed, at, size, bytes, 16));
        if t.told != self.bases {
            if t.bases.size() < self.bases.len() as u64 * 4 { t.bases = vertices(d, self.bases.len() * 4); }
            q.write_buffer(&t.bases, 0, bytemuck::cast_slice(&self.bases));
            t.told.clone_from(&self.bases);
        }
        if self.arms.take(arms) {
            let order: &[u8] = bytemuck::cast_slice(&self.arms.order);
            if t.order.size() < order.len() as u64 { t.order = indices(d, order.len()); }
            if !order.is_empty() { q.write_buffer(&t.order, 0, order); }
        }
        let arms: &[u8] = bytemuck::cast_slice(&self.arms.corners);
        if t.wore != arms {
            if t.arms.size() < arms.len() as u64 { t.arms = vertices(d, arms.len()); }
            if !arms.is_empty() { q.write_buffer(&t.arms, 0, arms); }
            t.wore.clear();
            t.wore.extend_from_slice(arms);
        }
        for c in &self.all {
            if let Some(i) = t.kept.iter().position(|k| k.0 == c.fine.id) { let k = t.kept.remove(i); t.kept.push(k); continue; }
            let order: &[u8] = bytemuck::cast_slice(&c.fine.order);
            let (corners, by) = (vertices(d, c.fine.corners.len() * size_of::<Vertex>()), indices(d, order.len()));
            q.write_buffer(&corners, 0, bytemuck::cast_slice(&c.fine.corners));
            q.write_buffer(&by, 0, order);
            t.kept.push((c.fine.id, corners, by, c.fine.order.len() as u32));
        }
        let over = t.kept.len().saturating_sub(KEPT.max(self.all.len()));
        t.kept.drain(..over);
    }

    /// Draws what was sent, and says in how many calls. `arms`: how many corners those have.
    pub(crate) fn draw(&self, p: &mut RenderPass<'_>, gpu: &Gpu, arms: u32) -> u32 {
        let Some(t) = self.table.as_ref().filter(|_| arms > 0 || !self.all.is_empty()) else { return 0; };
        p.set_pipeline(&gpu.pipes.weapon_mesh);
        p.set_bind_group(2, &t.group, &[]);
        if arms > 0 { p.set_vertex_buffer(0, t.arms.slice(..)); p.set_vertex_buffer(1, t.bases.slice(..)); p.set_index_buffer(t.order.slice(..), IndexFormat::Uint32); p.draw_indexed(0..arms, 0, 0..1); }
        for (k, c) in self.all.iter().enumerate() {
            let Some((_, corners, order, n)) = t.kept.iter().find(|k| k.0 == c.fine.id) else { continue; };
            // Only what strikes says for each pixel how far off it is, which costs more than leaving that to the card.
            p.set_pipeline(if c.line.is_some_and(|l| l.share > 0.) { gpu.late(Late::Struck) } else { &gpu.pipes.weapon_mesh });
            p.set_vertex_buffer(0, corners.slice(..));
            p.set_vertex_buffer(1, t.bases.slice((k as u64 + 1) * 4..));
            p.set_index_buffer(order.slice(..), IndexFormat::Uint32);
            p.draw_indexed(0..*n, 0, 0..1);
        }
        u32::from(arms > 0) + self.all.len() as u32
    }

    /// Every corner as the shader lays it.
    #[cfg(test)]
    pub(crate) fn corners(&self, cam: &Camera) -> Vec<Vertex> {
        let eye = vector(cam.eye);
        let mut all: Vec<Vertex> = vec![];
        for (k, c) in self.all.iter().enumerate() {
            for (face, fine) in self.of(k).chunks_exact(3).zip(c.fine.faces()) {
                if c.grown.is_some_and(|g| !super::faces(&[0, 1, 2].map(|i| g.lays(face[i])), eye)) { continue; }
                all.extend(c.fine.order[fine].iter().map(|&i| {
                    let mut v = between(face, &c.fine.corners[i as usize]);
                    if let Some(g) = c.grown { v = g.lays(v); }
                    if let Some(line) = c.line { line.sinks(&mut v, cam); }
                    v
                }));
            }
        }
        all
    }
    /// How many bytes go to the card in a picture in which all of it moves, and how many stay there.
    #[cfg(test)]
    pub(crate) fn weighs(&self) -> (usize, usize) {
        (self.big.len() * 32 + self.all.len() * HEAD * 16, self.all.iter().map(|c| c.fine.corners.len() * size_of::<Vertex>() + c.fine.order.len() * 4).sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corner(x: f32, y: f32) -> Vertex { Vertex { at: [x, y, 0.], normal: [0., 0., 1.], local: [x, y, 0.], color: [1.; 4], depth: 0.02 } }
    fn whole(s: &Shared) -> Vec<Vertex> { s.order.iter().map(|&i| s.corners[i as usize]).collect() }
    fn same(a: &[Vertex], b: &[Vertex]) -> bool { bytemuck::cast_slice::<_, u8>(a) == bytemuck::cast_slice::<_, u8>(b) }

    /// Every corner of an arm goes to the card once, its faces are the same as before, and their order goes only when it is another one.
    #[test]
    fn a_corner_that_faces_share_is_sent_once() {
        // A sheet of four by four places that is bent a little more each time.
        let sheet = |bent: f32| -> Vec<Vertex> {
            (0..18).flat_map(|f| {
                let (x, y) = ((f / 2 % 3) as f32, (f / 6) as f32);
                if f % 2 == 0 { [(x, y), (x + 1., y), (x, y + 1.)] } else { [(x + 1., y), (x + 1., y + 1.), (x, y + 1.)] }
            }).map(|(x, y)| { let mut v = corner(x, y); v.at[2] = bent * x * x; v }).collect()
        };
        let mut s = Shared::default();
        assert!(s.take(&sheet(0.)));
        assert_eq!((s.order.len(), s.corners.len()), (54, 16));
        for bent in [0., 0.1, 0.7] {
            assert!(!s.take(&sheet(bent)), "its faces have the same corners when it is bent by {bent}");
            assert!(same(&whole(&s), &sheet(bent)));
        }
        // Another thing in the hand, and nothing at all.
        assert!(s.take(&sheet(0.2)[..30]));
        assert!(same(&whole(&s), &sheet(0.2)[..30]));
        assert!(s.take(&[]) && s.corners.is_empty());
    }

    /// Two corners that only happen to lie in one place are told apart once they do not, and it comes to rest then.
    #[test]
    fn corners_that_part_stay_apart() {
        let two = |off: f32| { let mut v = [corner(0., 0.), corner(1., 0.), corner(1., 0.), corner(0., 0.), corner(1., 0.), corner(1., 0.)]; for v in &mut v[4..] { v.at[1] = off; } v };
        let mut s = Shared::default();
        assert!(s.take(&two(0.)));
        assert_eq!(s.corners.len(), 2);
        assert!(s.take(&two(0.5)));
        assert_eq!(s.corners.len(), 3);
        assert!(same(&whole(&s), &two(0.5)));
        for off in [0., 0.5, 0., 0.3] {
            assert!(!s.take(&two(off)), "they were put together again");
            assert!(same(&whole(&s), &two(off)));
        }
    }
}
