//! What a made room is furnished with, line by line.

use super::Leaf;
use crate::state::World;

#[derive(Default)]
pub(super) struct Room;
impl Leaf for Room {
    fn rows(&self, _w: &World) -> Vec<(&'static str, String)> { vec![] }
}
