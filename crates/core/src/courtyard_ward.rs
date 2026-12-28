//! The ward about the crossing stones and the hearth next to them holds even while the crystal is out.

use crate::{World, land::{SKY, Spot, YARD_H}, map::{Floor, TENDED, Thing, ThingKind}};

/// The socket and the places where a guest can take shape, by preference.
pub const COURTYARD_SOCKET: (f32, f32) = (58.5, 53.5);
pub const LANDING_PADS: [(f32, f32); 5] = [(59.5, 53.5), (59.5, 52.5), (59.5, 54.5), (60.5, 52.5), (60.5, 54.5)];
/// The paving it holds, from the north west corner up to the south east edge.
pub const WARD_BOUNDS: ((i32, i32), (i32, i32)) = ((58, 48), (63, 55));
/// The open-sided roof over the tally stone. Southwards, the crossing stones are under the sky.
pub const INN_BOUNDS: ((i32, i32), (i32, i32)) = ((58, 49), (63, 52));
pub const INN_HEARTH: (f32, f32) = (61.5, 49.5);
const SEATS: [(f32, f32); 2] = [(59.5, 49.5), (62.5, 50.5)];
const POSTS: [(f32, f32); 4] = [(58.5, 49.5), (62.5, 49.5), (58.5, 51.5), (62.5, 51.5)];

impl Floor {
    pub(crate) fn has_courtyard_ward(&self) -> bool { self.is_land() && (self.w, self.h) == (crate::land::W, crate::land::H) }

    pub fn courtyard_ward(&self, x: f32, y: f32) -> bool {
        let ((west, north), (east, south)) = WARD_BOUNDS;
        self.has_courtyard_ward() && (west as f32..east as f32).contains(&x) && (north as f32..south as f32).contains(&y)
    }

    /// The hearth and the benches have different uses from those in the workshops.
    pub(crate) fn is_inn_hearth(&self, t: &Thing) -> bool {
        self.has_courtyard_ward() && t.kind == ThingKind::Brazier && (t.x, t.y) == INN_HEARTH
    }

    pub(crate) fn is_inn_seat(&self, t: &Thing) -> bool {
        self.has_courtyard_ward() && t.kind == ThingKind::Bench && SEATS.contains(&(t.x, t.y))
    }

    /// The arcade goes into a courtyard brought back from an older save, too. Its small fixtures fit between the
    /// walking lanes. They lay no solid tiles, so nobody already standing there has to be moved.
    pub(crate) fn lays_inn(&mut self) -> Vec<usize> {
        use ThingKind::*;
        if !self.has_courtyard_ward() || self.over.len() != self.tiles.len() || self.things.iter().any(|t| self.is_inn_hearth(t)) { return vec![]; }
        let ((west, north), (east, south)) = INN_BOUNDS;
        let yard = Spot::Yard as usize;
        let mut roofed = vec![];
        for y in north..south { for x in west..east {
            let at = (y * self.w + x) as usize;
            if self.tiles[at].open() && self.room_at[at] == yard as i16 && self.ceil[at] >= SKY {
                self.ceil[at] = YARD_H + 2.45;
                self.over[at] = YARD_H + 3.2;
                roofed.push(at);
            }
        } }
        let mut stand = |kind, (x, y), face| {
            let at = self.idx(x, y);
            let flags = self.flags[at];
            let t = self.add_thing(kind, x, y, yard);
            (t.solid, t.face) = (false, face);
            if kind == Brazier { (t.on, t.state) = (true, TENDED); }
            self.flags[at] = flags;
        };
        stand(Brazier, INN_HEARTH, 0.);
        for (k, at) in SEATS.into_iter().enumerate() { stand(Bench, at, k as f32 * std::f32::consts::FRAC_PI_2); }
        stand(Table, (61.5, 50.5), 0.);
        for at in POSTS { stand(Post, at, 0.); }
        stand(Banner, (58.55, 50.25), 0.);
        roofed
    }

    pub(crate) fn courtyard_ward_tile(&self, tile: usize) -> bool {
        if !self.has_courtyard_ward() { return false; }
        let w = self.w as usize;
        self.courtyard_ward((tile % w) as f32, (tile / w) as f32)
    }
}

impl World {
    pub fn under_courtyard_ward(&self) -> bool { self.floor.courtyard_ward(self.player.x, self.player.y) }

    pub(crate) fn inn_heard(&mut self) {
        let ((west, north), (east, south)) = INN_BOUNDS;
        let here = (0..self.seats()).filter(|&k| {
            let p = self.seat(k);
            k != self.seated() && self.stands(k)
                && (west as f32..east as f32).contains(&p.x) && (north as f32..south as f32).contains(&p.y)
        }).count();
        let company = match here { 0 => "The hearth is yours a while.".into(), 1 => "One delver is under this roof with you.".into(), n => format!("{n} delvers are under this roof with you.") };
        self.say(format!("{company} Settle your trade at the tally stone before you go."));
    }
}
