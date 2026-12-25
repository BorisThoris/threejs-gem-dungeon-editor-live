//! Up to four machines in one dungeon. Every machine works out the whole world for itself; what travels is what each player did.
//!
//! - `line`: how a handful of bytes gets from one machine to another, or does not. `wire` is one in memory, as bad as asked for;
//!   `udp` the own network; `relay` between accounts, over Steam with the feature `steam`.
//! - `session`: who is in the party, which step each input counts for, coming in, falling out, mending, and who orders it all.
//! - `party`: what the session asks of the rules. `world` answers it with one dungeon that all are in, `apart`
//!   with a world for each player.
//! - `item` and `packet`: what is on the line, and the only place where a stranger's bytes are read.
//!
//! No clock here: whoever calls says what time it is, in milliseconds.

pub mod apart;
pub mod bytes;
pub mod item;
pub mod line;
pub mod packet;
pub mod party;
#[cfg(not(target_arch = "wasm32"))]
pub mod relay;
pub mod session;
pub mod tuning;
#[cfg(not(target_arch = "wasm32"))]
pub mod udp;
pub mod wire;
pub mod world;

pub use line::{Line, Peer};
pub use party::Party;
pub use session::{Session, Told};

/// How many can play together.
pub const SEATS: usize = 4;

/// A number for the rules and data this was built from. Two machines that do not have the same one cannot play together.
pub fn rules() -> u64 { const N: &str = env!("GEM_RULES"); N.parse().expect("a number, from build.rs") }
/// The same with what was read from files besides, such as creatures somebody has made.
pub fn rules_with(extra: &[u8]) -> u64 { if extra.is_empty() { rules() } else { bytes::sum(rules(), extra) } }

/// A number nobody can guess, for `Session`: from the system's own dice, as the rules may not.
pub fn dice() -> u64 { use std::hash::{BuildHasher, Hasher}; std::hash::RandomState::new().build_hasher().finish() }
