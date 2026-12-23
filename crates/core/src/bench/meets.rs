//! What two stuffs do where they meet, changed for the lab alone.

use super::Leaf;
use crate::state::World;

#[derive(Default)]
pub(super) struct Meets;
impl Leaf for Meets {
    fn rows(&self, _w: &World) -> Vec<(&'static str, String)> { vec![] }
}
