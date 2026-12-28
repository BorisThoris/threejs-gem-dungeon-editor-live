//! Who has something to say, what, and when. Nothing here is written for a moment: a line is picked by rules from what is
//! true and from what the one who says it can have noticed, and it is joined from pieces that can be recorded beforehand.
//!
//! `facts` is what there is to know, `rules` how a row of the content is written, `content` the rows themselves, `talk` the
//! turns: who speaks, who answers, who is cut off, and what has been used up. `notice` reads the `World` for them, and `murmur`
//! is their voice while there are no recordings. `pieces` lists everything that can ever be said.
//!
//! All of it only reads the `World`. The same seed and the same input give the same run whether anybody listens or not, and
//! the same words if the same has been heard before.

pub mod content;
pub mod facts;
pub mod murmur;
pub mod notice;
pub mod pieces;
pub mod rules;
pub mod talk;

pub use facts::{Fact, Val, Who};
pub use notice::Ears;
pub use talk::{Line, Said, Talk};
