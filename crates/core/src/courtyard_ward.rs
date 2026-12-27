//! The stones around the courtyard's socket hold a ward, even while the crystal is out.

use crate::{World, map::Floor};

/// The socket and the places where a guest can take shape, by preference.
pub const COURTYARD_SOCKET: (f32, f32) = (58.5, 53.5);
pub const LANDING_PADS: [(f32, f32); 5] = [(59.5, 53.5), (59.5, 52.5), (59.5, 54.5), (60.5, 52.5), (60.5, 54.5)];
/// The paving it holds, from the north west corner up to the south east edge.
pub const WARD_BOUNDS: ((i32, i32), (i32, i32)) = ((58, 51), (61, 55));

impl Floor {
    pub(crate) fn has_courtyard_ward(&self) -> bool { self.is_land() && (self.w, self.h) == (crate::land::W, crate::land::H) }

    pub fn courtyard_ward(&self, x: f32, y: f32) -> bool {
        let ((west, north), (east, south)) = WARD_BOUNDS;
        self.has_courtyard_ward() && (west as f32..east as f32).contains(&x) && (north as f32..south as f32).contains(&y)
    }

    pub(crate) fn courtyard_ward_tile(&self, tile: usize) -> bool {
        if !self.has_courtyard_ward() { return false; }
        let w = self.w as usize;
        self.courtyard_ward((tile % w) as f32, (tile / w) as f32)
    }
}

impl World {
    pub fn under_courtyard_ward(&self) -> bool { self.floor.courtyard_ward(self.player.x, self.player.y) }
}
