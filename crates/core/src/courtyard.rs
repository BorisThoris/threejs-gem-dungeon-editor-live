//! Where the courtyard can hear a crossing and where a visitor may take shape.

use crate::courtyard_ward::{COURTYARD_SOCKET, LANDING_PADS};
use crate::land::Spot;
use crate::map::{SOLID, Tile};
use crate::nav;
use crate::tuning::{PLAYER_R, party::{APART, SOCKET_REACH}};
use crate::{Act, Mode, Phase, World};
use gem_matter::same::Same;

impl World {
    pub(crate) fn has_courtyard(&self) -> bool {
        self.depth == 0 && self.floor.has_courtyard_ward() && !self.sim.lab
    }

    /// There is a courtyard here and its floor can be played.
    pub fn on_courtyard(&self) -> bool { self.has_courtyard() && self.phase == Phase::Play }

    /// The socket is within reach of the player who is seated.
    pub fn at_courtyard_socket(&self) -> bool {
        if !self.on_courtyard() || !self.player.stands() || self.lies_down()
            || matches!(self.player.act, Act::Attack | Act::Kick) { return false; }
        let ((x, y), (a, b)) = ((self.player.x, self.player.y), COURTYARD_SOCKET);
        (x - a).hypotenuse(y - b) <= SOCKET_REACH && self.level_with(a, b) && nav::clear(&self.floor, x, y, a, b, true)
    }

    /// The first clear stone in the courtyard. Wait if nobody can take shape on one.
    pub fn courtyard_arrival(&self) -> Option<(f32, f32)> {
        if !self.on_courtyard() { return None; }
        let f = &self.floor;
        LANDING_PADS.into_iter().find(|&(x, y)| {
            let i = f.idx(x, y);
            f.tiles[i] == Tile::Floor && f.flags[i] & SOLID == 0 && f.room_of(x, y) == Spot::Yard as i32
                && !nav::bumps(f, x, y, PLAYER_R, &self.sim.walk)
                && !f.things.iter().any(|t| !t.gone && f.idx(t.x, t.y) == i)
                && !self.mobs.iter().any(|m| !m.gone && m.mode != Mode::Dead && (m.x - x).hypotenuse(m.y - y) < APART)
                && !self.everybody().any(|(_, p)| (p.x - x).hypotenuse(p.y - y) < APART)
        })
    }
}
