//! What a floor was built as, before anybody came to live in it: three things that are decided apart from one another and are
//! kept side by side for every room. Its **shape** and how it is joined to the next (`delve`), what it is **made of** (a mix of
//! grounds rather than one of them), and what it was **for**. A temple can stand in moss, and a prison be round.
//!
//! The order in which `delve` settles them, so that each can ask about what is before it: the mission (which rooms, and what
//! leads where), the house and its wings, purposes, shapes and drawings, places on the map, what each is made of, what stands
//! in it. Nobody overwrites what an earlier step has settled: whoever gives purposes takes rooms that are still `Any`.

use crate::map::{Biome, Floor};

/// The whole floor: what somebody once meant by it. `Delve` is only dug.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum House { #[default] Delve, Fortress, Temple, Palace, Prison, College }
crate::pack::pack_enum!(House { Delve, Fortress, Temple, Palace, Prison, College });

/// How a room is laid out, whatever size it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Shape { /// Four walls, more or less.
    #[default] Chamber, /// Small enough to be at both ends of at once.
    Cell, /// Longer than it is wide, by a good deal.
    Gallery, /// Big, and open from side to side.
    Hall, /// A walk all round something in the middle.
    Court, Round, /// Two halls through one another.
    Cross, /// One arm longer than the other.
    Ell, /// A room with another in it.
    Nested, /// Nobody built it.
    Cave }
crate::pack::pack_enum!(Shape { Chamber, Cell, Gallery, Hall, Court, Round, Cross, Ell, Nested, Cave });

/// What a room was for. Wings are given theirs with the house; the rest is for whoever has a use for a room.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Purpose { /// Nobody has said.
    #[default] Any,
    Barracks, Armoury, Refectory, Library, Chapel, Prison, Throne, Garden, Stores,
    Shrine, Workshop, Nursery, Archive, Market, Haven, Mine }
crate::pack::pack_enum!(Purpose { Any, Barracks, Armoury, Refectory, Library, Chapel, Prison, Throne, Garden, Stores, Shrine, Workshop, Nursery, Archive, Market, Haven, Mine });

impl Purpose {
    /// Said on the way into the first such room of a floor.
    pub fn line(self) -> &'static str {
        match self {
            Purpose::Barracks => "Bunks, made up in rows. Nobody has been relieved in a long while.",
            Purpose::Armoury => "Racks along the walls. Somebody took stock, and then took the rest.",
            Purpose::Refectory => "Long tables. The places are still laid.",
            Purpose::Library => "Books to the ceiling, and quiet between them.",
            Purpose::Chapel => "Pews, all facing the same stone face.",
            Purpose::Prison => "Cells. All of them are open.",
            Purpose::Throne => "A hall built to make whoever came in feel small.",
            Purpose::Garden => "Somebody kept a garden down here, without any sun.",
            Purpose::Stores => "Stores, stacked for a siege that must have come.",
            _ => crate::delve::trades::line(self),
        }
    }
}

/// Of what a place is made: so much of each `Biome`, in their order. What is not said to be anything is nothing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Blend(pub [u8; 6]);
crate::pack::pack_tuple!(Blend 0 a);
impl Blend {
    pub fn of(b: Biome) -> Blend { let mut w = [0; 6]; w[b as usize] = 255; Blend(w) }
    /// How much of all there is here is this, 0 to 1.
    pub fn share(&self, b: Biome) -> f32 { let all: u32 = self.0.iter().map(|v| *v as u32).sum(); if all == 0 { 0. } else { self.0[b as usize] as f32 / all as f32 } }
}

/// Rooms that belong together. The first of a floor's wings is the body of the house, which the others open off.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Wing { pub purpose: Purpose }
crate::pack::pack!(Wing { purpose });

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Site { pub shape: Shape, /// Which of `Plan::wings`.
    pub wing: u8, pub purpose: Purpose, pub blend: Blend }
crate::pack::pack!(Site { shape, wing, purpose, blend });

/// `sites` has one for each of the floor's rooms, or none at all where nobody planned anything.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Plan { pub house: House, pub wings: Vec<Wing>, pub sites: Vec<Site> }
crate::pack::pack!(Plan { house, wings, sites });

impl Floor {
    /// Whether nobody is to lie in wait there.
    pub fn haven(&self, room: usize) -> bool { self.site(room).purpose == Purpose::Haven }
    /// What was meant by a room. Where nothing was, it is made of what its biome says and is for nothing.
    pub fn site(&self, room: usize) -> Site {
        let mut s = self.plan.sites.get(room).copied().unwrap_or_default();
        if s.blend == Blend::default() && let Some(r) = self.rooms.get(room) { s.blend = Blend::of(r.biome); }
        s
    }
}
