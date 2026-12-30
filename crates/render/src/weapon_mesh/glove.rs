//! First-person gloves baked from a weighted hand mesh. Coordinates are in the grip frame.

use super::{Vertex, array};
use gem_matter::V;

// Pinned source and regeneration instructions are in docs/VIEWMODEL-GLOVES.md.
const MESH: &[u8] = include_bytes!("glove.bin");
const VERTEX_BYTES: usize = 12;

fn word(at: usize) -> [u8; 2] {
    [MESH[at], MESH[at + 1]]
}

// Closed pose indices in the baked asset. Pose zero is the common open hand.
#[derive(Clone, Copy)]
pub(super) enum Shape { Maul = 1, Greatsword, Sword, Axe, Knife, Spear, Bill, Pick, Staff, Flail, Shield, Lantern, Torch,
    Bow, Nock, NockRelease, CrossbowTrigger, CrossbowBrace, CrossbowHook, CrossbowPinch, Fist }

impl Shape {
    pub(super) fn along(self) -> f32 {
        match self { Self::Knife | Self::Torch => 0.84, Self::Flail => 0.92, Self::Lantern => 0.89, _ => 1. }
    }
}

pub(super) fn vertices(shape: Shape, side: usize, open: bool, radius: f32) -> Vec<Vertex> {
    let count = u16::from_le_bytes(word(0)) as usize;
    let index_count = u16::from_le_bytes(word(2)) as usize;
    let pose = match (shape, open) {
        (Shape::Nock, true) => Shape::NockRelease as usize,
        (_, true) => 0,
        (_, false) => shape as usize,
    };
    let sign = if side == 0 { -1. } else { 1. };
    let start = 4 + pose * count * VERTEX_BYTES;
    let indices = MESH.len() - index_count * 2;
    let open_adjust = if pose == 0 { radius - 0.046 } else { 0. };
    let along = shape.along();
    let points: Vec<_> = (0..count).map(|i| {
        let at = start + i * VERTEX_BYTES;
        let s = |i: usize| f32::from(i16::from_le_bytes(word(at + i * 2)));
        let position = V(s(0) * 0.00001, (s(1) * 0.00001 + open_adjust) * sign, s(2) * 0.00001 * along);
        let normal = V(s(3), s(4) * sign, s(5) / along).norm();
        // Rest coordinates keep the leather grain and dark wrist binding on the same
        // texels while the fingers open and close.
        let rest = 4 + i * VERTEX_BYTES;
        let local = |axis: usize| f32::from(i16::from_le_bytes(word(rest + axis * 2))) * 0.00001;
        let wrist = ((local(0) + 0.146) / 0.042).clamp(0., 1.);
        let light = 0.76 + 0.24 * wrist;
        Vertex { at: array(position), normal: array(normal), local: [local(0) * 5., local(1) * 5., local(2) * 5.],
            color: [0.76 * light, 0.66 * light, 0.56 * light, 0.23], depth: 0.02 }
    }).collect();
    (0..index_count).map(|i| {
        let index = if side == 0 { i / 3 * 3 + 2 - i % 3 } else { i };
        points[u16::from_le_bytes(word(indices + index * 2)) as usize]
    }).collect()
}

/// The glove's own vertex at every place in the list it is drawn from.
pub(super) fn corners(side: usize) -> impl Iterator<Item = u16> {
    let index_count = u16::from_le_bytes(word(2)) as usize;
    let indices = MESH.len() - index_count * 2;
    (0..index_count).map(move |i| {
        let i = if side == 0 { i / 3 * 3 + 2 - i % 3 } else { i };
        u16::from_le_bytes(word(indices + i * 2))
    })
}

/// For every place in that list, the first place that has the same vertex.
pub(super) fn first_corners(side: usize) -> &'static [u32] {
    static FIRST: [std::sync::OnceLock<Vec<u32>>; 2] = [const { std::sync::OnceLock::new() }; 2];
    FIRST[side].get_or_init(|| {
        let mut seen = vec![u32::MAX; u16::from_le_bytes(word(0)) as usize];
        corners(side).enumerate().map(|(i, k)| { let first = &mut seen[k as usize]; if *first == u32::MAX { *first = i as u32; } *first }).collect()
    })
}

/// The semantic digit and distal marker for each indexed vertex in the baked mesh.
#[cfg(test)]
pub(super) fn digits(side: usize) -> impl Iterator<Item = (u8, bool)> {
    let count = u16::from_le_bytes(word(0)) as usize;
    let index_count = u16::from_le_bytes(word(2)) as usize;
    let indices = MESH.len() - index_count * 2;
    (0..index_count).map(move |i| {
        let i = if side == 0 { i / 3 * 3 + 2 - i % 3 } else { i };
        let vertex = u16::from_le_bytes(word(indices + i * 2)) as usize;
        let digit = MESH[indices - count + vertex];
        (digit & 7, digit & 8 != 0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_is_bent_once_for_six_triangles_is_the_same_vertex_in_all_of_them() {
        for side in 0..2 {
            let first = first_corners(side);
            for open in [false, true] {
                let all = vertices(Shape::Sword, side, open, 0.034);
                assert_eq!(first.len(), all.len());
                for (i, &k) in first.iter().enumerate() {
                    let (a, b) = (&all[i], &all[k as usize]);
                    assert!(k as usize <= i && (a.at, a.normal, a.local, a.color) == (b.at, b.normal, b.local, b.color));
                }
            }
            assert!(first.iter().enumerate().filter(|(i, k)| *i == **k as usize).count() * 4 < first.len());
        }
    }
}
