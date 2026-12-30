//! The page for whoever builds the game and wants to be somewhere, or to have something out of the way: a big bomb, a dig, and
//! no harm to themselves. It opens first when the tools are asked for in a run. See `crate::might`.

use super::{Done, Leaf, turn};
use crate::state::World;
use crate::tries::Aim;
use crate::tuning::lab::{BLASTS, DIGS};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Deed { Blast, Dig, Unharmed, Go, Fill, Chart, Clear, Down }
impl Deed {
    const ALL: [Deed; 8] = [Deed::Blast, Deed::Dig, Deed::Unharmed, Deed::Go, Deed::Fill, Deed::Chart, Deed::Clear, Deed::Down];
    fn name(self) -> &'static str { match self { Deed::Blast => "big bomb", Deed::Dig => "dig", Deed::Unharmed => "god mode", Deed::Go => "go there", Deed::Fill => "fill up", Deed::Chart => "show map", Deed::Clear => "clear floor", Deed::Down => "floor down" } }
    fn says(self) -> &'static str {
        match self {
            Deed::Blast => "Goes off where you look. Stand back, or have god mode on.",
            Deed::Dig => "Look at a wall for a way through, at the ground for a pit.",
            Deed::Unharmed => "Nothing takes a life or leaves a wound.",
            Deed::Go => "You stand where you look.",
            Deed::Fill => "Lives, charges and ether, and no wounds.",
            Deed::Chart => "All of this floor but its secrets.",
            Deed::Clear => "Whoever would fight you here is dead.",
            Deed::Down => "The next floor, at once.",
        }
    }
}

pub(super) struct Might { deed: usize, blast: usize, dig: usize, pub unharmed: bool }
impl Default for Might { fn default() -> Might { Might { deed: 0, blast: 1, dig: 1, unharmed: false } } }
impl Might {
    fn deed(&self) -> Deed { Deed::ALL[self.deed] }
    /// Whether it goes on for as long as it is held down.
    pub fn goes_on(&self) -> bool { self.deed() == Deed::Dig }
}
impl Leaf for Might {
    fn rows(&self, _w: &World) -> Vec<(&'static str, String)> {
        let size = match self.deed() { Deed::Blast => format!("{} tiles", BLASTS[self.blast]), Deed::Dig => format!("{} across", DIGS[self.dig]), _ => "-".into() };
        vec![("tool", self.deed().name().into()), ("size", size), ("god mode", if self.unharmed { "on" } else { "off" }.into())]
    }
    fn text(&self, _w: &World) -> Vec<String> { vec![self.deed().says().into()] }
    fn does(&self) -> &'static str { self.deed().name() }
    fn turn(&mut self, _w: &mut World, row: usize, by: i32) {
        match (row, self.deed()) {
            (0, _) => turn(&mut self.deed, by, Deed::ALL.len()),
            (1, Deed::Blast) => turn(&mut self.blast, by, BLASTS.len()),
            (1, Deed::Dig) => turn(&mut self.dig, by, DIGS.len()),
            (1, _) => {}
            _ => self.unharmed = !self.unharmed,
        }
    }
    fn act(&mut self, w: &mut World, aim: &Aim) -> Done {
        let (blast, dig) = (BLASTS[self.blast], DIGS[self.dig]);
        let did = match self.deed() {
            Deed::Blast => w.lab_do(|w| w.lab_blast(blast, aim)),
            Deed::Dig => w.lab_do(|w| w.lab_dig(dig, aim)),
            Deed::Unharmed => { self.unharmed = !self.unharmed; return Done::Say(if self.unharmed { "God mode is on" } else { "God mode is off" }.into()); }
            Deed::Go => w.lab_do(|w| w.lab_go(aim)),
            Deed::Fill => { w.lab_do(World::lab_fill); Ok(()) }
            Deed::Chart => { w.lab_chart(); Ok(()) }
            Deed::Clear => w.lab_do(World::lab_clear),
            Deed::Down => w.lab_do(World::lab_down),
        };
        match did { Ok(()) => Done::Nothing, Err(e) => Done::Say(e.into()) }
    }
}
