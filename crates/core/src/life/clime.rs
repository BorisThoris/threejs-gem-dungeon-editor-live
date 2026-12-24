//! What a room is like: how wet, how warm, how dark, how much stirs in it. Read off what is really there, a room at a time,
//! and carried on into the next by whatever is open between them.

use crate::state::*;

/// What there is to say about the air of a room, in the order a `Clime` has it. Each is 0 to 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Air { Damp, Warm, Dark, /// How much it moves.
    Draught, /// What is rotting in it, and what grows on that.
    Rot, Ether, Charge, /// How near the roof is to coming down.
    Loose, Loud, /// How many live here.
    Crowd }
impl Air { pub const ALL: [Air; 10] = { use Air::*; [Damp, Warm, Dark, Draught, Rot, Ether, Charge, Loose, Loud, Crowd] }; }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Clime(pub [f32; 10]);
crate::pack::pack_tuple!(Clime 0 a);
impl Clime { pub fn of(&self, a: Air) -> f32 { self.0[a as usize] } }

impl World {
    /// The air at a point; that of nowhere in particular is all noughts.
    pub fn clime(&self, x: f32, y: f32) -> Clime { usize::try_from(self.floor.room_of(x, y)).ok().and_then(|r| self.life.climes.get(r)).copied().unwrap_or_default() }
    pub(crate) fn clime_lay(&mut self) { self.life.climes = vec![Clime::default(); self.floor.rooms.len()]; }
    pub(crate) fn clime_step(&mut self) {}
}
