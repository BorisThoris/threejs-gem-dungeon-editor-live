//! The player's own arms in a picture. They are bent anew in every one, but which corners their faces share stays as it is until something
//! else lies on them. So each corner is laid once, and the order of the faces goes to the card only when it is another one.

use super::Vertex;

/// `places`: what one arm is laid from, for as long as that takes.
#[derive(Default)]
pub(crate) struct Flesh { pub(super) places: Vec<Vertex>, pub(super) corners: Vec<Vertex>, pub(super) order: Vec<u32> }

impl Flesh {
    pub(crate) fn clear(&mut self) { self.corners.clear(); self.order.clear(); }
    pub(crate) fn is_empty(&self) -> bool { self.order.is_empty() }
    /// What is worn on an arm has corners of its own to every face.
    pub(super) fn wears(&mut self, corners: impl Iterator<Item = Vertex>) {
        let from = self.corners.len() as u32;
        self.corners.extend(corners);
        self.order.extend(from..self.corners.len() as u32);
    }
    /// Three corners for each face, one after another.
    #[cfg(test)]
    pub(crate) fn faces(&self) -> Vec<Vertex> { self.order.iter().map(|&i| self.corners[i as usize]).collect() }
}
