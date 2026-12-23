//! Ground that gives way.

use crate::map::Floor;
use crate::state::World;

/// Something that went down before the player did.
#[derive(Clone, Debug)]
pub struct Fallen;
crate::pack::pack!(Fallen {});

pub(crate) fn holes(_f: &Floor, _walk: &mut [bool], _thru: &mut [bool]) {}

impl World {
    pub(crate) fn ground_lay(&mut self) {}
    pub(crate) fn ground_step(&mut self) {}
    pub(crate) fn ground_lands(&mut self) {}
}
