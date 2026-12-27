//! What a session asks of a world. The session knows nothing else of the rules.

use crate::SEATS;
use gem_core::tape::Between;
use gem_core::{Delver, Event, Input};

pub trait Party: Sized {
    /// One step, with what each seat was given. A seat where nobody is gets nothing.
    fn step(&mut self, given: &[Input; SEATS]);
    /// Something chosen in a menu, between two steps.
    fn does(&mut self, seat: usize, what: &Between);
    /// Somebody has come and has a body from now on; and one who has is gone for good. Nobody else's seat changes by it.
    fn comes(&mut self, seat: usize, delver: Delver);
    fn goes(&mut self, seat: usize);
    /// Takes out what has just been seen and heard in the last step, by whoever sits there. Asked for on every machine after every
    /// step, and no machine's world may differ by it: so everybody's goes, and only that seat's into `into`.
    fn heard(&mut self, _seat: usize, _into: &mut Vec<Event>) {}
    /// What it all comes to, by parts: `gem_core::tape::sums`. The same on two machines as long as they are in step.
    fn sums(&self) -> Vec<(&'static str, u64)>;
    /// All of it as text, and a world out of that. The one that is read goes on to the bit like the one that was written, which
    /// nobody reads again. None while it cannot be saved.
    fn save(&self) -> Option<String>;
    fn read(text: &str) -> Option<Self>;
    /// They have just come to a floor: here others can join them.
    fn landing(&self) -> bool;
    /// There is a place for a guest to arrive in the courtyard.
    fn courtyard_open(&self) -> bool { false }
    /// The guest crosses at this step if there is still a place for them.
    fn crosses(&mut self, _seat: usize, _delver: Delver) -> bool { false }
}
