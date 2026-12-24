//! What answers a sound: every room the ears are joined to by an open way, each by how much air is in it and how far one
//! would walk to it. So a great hall is heard round the corner before it is seen, and a shut door takes it away.

use crate::scene::Room;
use gem_core::map::Floor;
use gem_core::nav::{FAR, Field};

/// Out of doors nothing comes back but a little off the walls and the crags.
pub const OPEN: Room = Room { t60: 0.5, damp: 1800., wet: 0.1, low: 0.5 };
/// Every so many tiles of the way take all but a third of an answer.
const FADES: f32 = 5.;
/// The most a sky counts for, in tiles: it is endless, and gives nothing back.
const SKY: f32 = 160.;
/// How high an ordinary room is: one of these answers by its floor alone.
const HIGH: f32 = 3.;

/// Room by room: tiles with a roof, the sum of how high it is over them, and the shortest way to one.
#[derive(Clone, Copy)]
struct Part { n: f32, high: f32, way: u16 }
const NONE: Part = Part { n: 0., high: 0., way: FAR };

/// `says` is what each room answers by itself (`answers::rooms`). `walk` was flooded from the ears; `inside` is the room they are in, for where nobody can walk to anything.
pub fn around(f: &Floor, walk: &Field, inside: Option<usize>, says: &[Room]) -> Room {
    let (mut parts, mut sky) = (vec![NONE; f.rooms.len()], NONE);
    let land = f.is_land();
    for i in 0..f.tiles.len() {
        let Ok(r) = usize::try_from(f.room_at[i]) else { continue };
        if r >= parts.len() || !f.tiles[i].open() { continue; }
        let open = land && f.ceil[i] >= gem_core::land::SKY;
        let p = if open { &mut sky } else { &mut parts[r] };
        (p.n, p.high, p.way) = (p.n + 1., p.high + if open { 0. } else { f.ceil[i] - f.ground[i] }, p.way.min(walk.d.get(i).copied().unwrap_or(FAR)));
    }
    let (mut all, mut sum) = (0., Room { t60: 0., damp: 0., wet: 0., low: 0. });
    let mut add = |k: f32, r: Room| { all += k; sum.t60 += k * r.t60; sum.damp += k * r.damp; sum.wet += k * r.wet; sum.low += k * r.low; };
    let fade = |way: u16| (-(way as f32) / FADES).exp();
    for ((r, p), says) in f.rooms.iter().zip(&parts).zip(says).filter(|((_, p), _)| p.way != FAR) {
        // Below ground a room is as large as its walls stand apart, whatever is in it.
        let area = if land { p.n } else { (r.w * r.h) as f32 } * (p.high / p.n / HIGH).max(0.3);
        add(area * fade(p.way), *says);
    }
    if sky.way != FAR { add(sky.n.min(SKY) * fade(sky.way), OPEN); }
    if all > 0. { return Room { t60: sum.t60 / all, damp: sum.damp / all, wet: sum.wet / all, low: sum.low / all }; }
    inside.and_then(|i| says.get(i)).copied().unwrap_or(OPEN)
}
