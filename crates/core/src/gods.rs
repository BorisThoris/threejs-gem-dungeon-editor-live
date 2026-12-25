//! Those who are a law of the world. None of them is ever met: what one knows of them is what they do, and by what name people
//! speak of them. Each is a row here, there from the day something in the game is theirs, and the handbook has a page for it once
//! that has happened to the player. People have no name for them but the one in `called`; the name they have in the old tales is the book's.

use crate::state::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum God { Hades, Hestia }
pub struct Law { pub name: &'static str, /// Its name in the records. Never to be changed.
    pub key: &'static str, pub called: &'static str, /// What they are the law of, and how that is seen.
    pub law: &'static str, pub shows: &'static str, /// Whether it is so now.
    pub now: fn(&World) -> bool }
impl God {
    pub const ALL: &'static [God] = &[God::Hades, God::Hestia];
    pub fn info(self) -> &'static Law {
        static T: [Law; 2] = [
            Law { name: "Hades", key: "hades", called: "Those below say the Host, and never his name.", law: "Every shape is lent, and he gets each one back. A gem has none yet, so it is on nobody's account.",
                shows: "The Warden counts the gems you carry, and knocks the number for him. On the last floor he answers.", now: |w| w.sim.warden.knocks.answered },
            Law { name: "Hestia", key: "hestia", called: "People only say the fire, or her house.", law: "Whoever tends a fire is at home by it.",
                shows: "With the door shut, the floor dry and nobody else there, nothing that hunts comes in.", now: |w| w.haven.holds },
        ];
        &T[self as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_a_key_of_its_own_that_a_save_can_hold() {
        for (i, g) in God::ALL.iter().enumerate() {
            let l = g.info();
            assert!(l.key.chars().all(|c| c.is_ascii_lowercase()) && God::ALL[..i].iter().all(|o| o.info().key != l.key), "{}", l.key);
        }
    }
}
