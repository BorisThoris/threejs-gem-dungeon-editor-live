//! A creature, painted and given its parts and powers. Kept as a sheet the game reads.

use super::Leaf;
use crate::state::World;

#[derive(Default)]
pub(super) struct Body;
impl Leaf for Body {
    fn rows(&self, _w: &World) -> Vec<(&'static str, String)> { vec![] }
}
