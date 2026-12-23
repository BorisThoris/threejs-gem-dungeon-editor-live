//! What one tells another. A cry is a sound like any other, but whoever is of the kind that makes it knows what it means, and
//! some others know that too. Nobody knows anything because one of them does.

use crate::map::MobKind;
use crate::state::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word { /// Look out.
    Beware, /// Here it is.
    Here, /// It hurts.
    Pain, /// Come with me.
    Come, /// There is something to eat.
    Food }
crate::pack::pack_enum!(Word { Beware, Here, Pain, Come, Food });
#[derive(Clone, Copy, Debug)]
pub struct Cry { pub x: f32, pub y: f32, pub by: u32, pub kind: MobKind, pub word: Word, /// Where what it is about was, for whoever understands.
    pub about: Option<(f32, f32)>, /// How far it carries, as a noise does.
    pub r: f32 }
crate::pack::pack!(Cry { x, y, by, kind, word, about, r });

impl World {
    pub(crate) fn herd_step(&mut self) { self.life.cries.clear(); }
}
