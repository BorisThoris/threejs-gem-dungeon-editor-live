//! Numbers of the line and the session. Steps are sixtieths of a second, times are milliseconds.

/// Bytes in one packet at most: more than this some networks on the way take apart, and then lose.
pub const MOST: usize = 1200;
/// Packets looked at in one turn. What else has come waits, so that a flood costs time and nothing more.
pub const HEARS: usize = 256;

/// Steps between giving an input and its counting: at the beginning, and the least and the most it becomes by itself.
pub const DELAY: u32 = 4;
pub const DELAY_LEAST: u32 = 2;
pub const DELAY_MOST: u32 = 15;
/// Steps between two times the delay grows; and how long all must have gone well before it shrinks by one.
pub const GROWS: u32 = 40;
/// It grows by as much as somebody had to wait, up to this.
pub const GROWS_BY: i32 = 3;
pub const CALM: u32 = 600;
/// If growing follows shrinking so soon, it was wrong to shrink, and the next time takes twice as long, up to so long.
pub const REGRET: u32 = 1200;
pub const CALM_MOST: u32 = 7200;

/// How far the pace of the shell's clock may be off to keep all abreast, and by how much for each step ahead or behind.
pub const PACE_MOST: f32 = 0.03;
pub const PACE_PER: f32 = 0.01;
/// Steps taken in one turn by whoever has a little to catch up, or much.
pub const HURRY: u32 = 2;
pub const RUSH: u32 = 8;
/// So many steps behind is much.
pub const FAR: u32 = 30;

/// How long all wait for somebody who is not heard. It comes back at a fifth of the speed, so that a machine that is always
/// late does not hold up the rest for ever.
pub const PATIENCE: f32 = 2500.;
pub const PATIENCE_BACK: f32 = 0.2;
/// The host is given more, since the party changes hands if it is really gone. Each further one in line waits longer still.
pub const GONE: u64 = 5000;
pub const NEXT_IN_LINE: u64 = 2000;
/// Nobody takes over from a host heard this lately.
pub const LATELY: u64 = 1000;
/// Who has stood still so long is taken out of the world. In that time they can come back to their own body.
pub const LEFT_FOR: u64 = 120_000;
/// Asking to come in: how often, and how long. Finding the way through a relay for the first time takes seconds of that.
pub const KNOCKS: u64 = 250;
pub const KNOCK_FOR: u64 = 20_000;
/// Between two calls to somebody whom the last one did not reach.
pub const CALLS_AGAIN: u64 = 1500;
/// Who has a seat and is not in after this long, with nothing heard, has lost it.
pub const COMING_FOR: u64 = 15_000;
/// How many milliseconds a courtyard seat is offered while its world is still on the way.
pub const COURTYARD_FOR: u64 = 30_000;
/// Milliseconds to answer a knock and to hear a waiting guest again.
pub const KNOCK_ANSWER_FOR: u64 = 20_000;
pub const KNOCK_HEARD_FOR: u64 = 3000;
/// Knocks or recent answers kept by one courtyard.
pub const KNOCKS_AT_DOOR: usize = 8;

/// Steps from the host's word to the first input of somebody new that counts, for it to get there.
pub const LEAD: u32 = 30;
/// Steps that are kept to be sent again. Who lacks an older one gets a save.
pub const KEPT: usize = 3600;
/// Inputs for steps further ahead than this are nobody's.
pub const AHEAD: u32 = 120;
/// Steps for one seat in one packet.
pub const RUN: usize = 512;
/// Menu choices in one step, and the letters of one: a step of each seat with all of them fits in one packet.
pub const DOES: usize = 4;
pub const WORDS: usize = 48;

/// Turns between two tellings of who is there.
pub const ROLL: u32 = 60;
/// The same for somebody who has only just come and may not know anybody yet.
pub const ROLL_COMING: u32 = 6;
/// Bytes of a save in a packet, how many of those a turn for each who needs it, and turns before one is sent again.
pub const PIECE: usize = 1100;
pub const PIECES: usize = 4;
pub const PIECE_AGAIN: u32 = 20;
/// No save is longer: the fullest floor takes 660,000 letters.
pub const SAVE_MOST: usize = 4 << 20;
/// Between two saves for the same seat, so that somebody who parts again and again does not stop the rest.
pub const SAVE_REST: u64 = 3000;
/// Marks kept to hold others' against.
pub const MARKS: usize = 16;
/// Things kept to be told to a shell that does not ask.
pub const TELLS: usize = 256;
/// The same for what is seen and heard: a step has a hundred at the very worst.
pub const HEARD: usize = 4096;
/// What there is of patience at least with somebody who is back.
pub const PATIENCE_LEAST: f32 = 600.;
/// Letters in a name.
pub const NAME: usize = 24;
/// The door of a machine at home that a party is behind, when nobody says another.
pub const DOOR: u16 = 4777;
