//! Earth against the yard. Three hundred years of rain have brought the hill down on it: behind the gatehouse the hill
//! goes on nearly to its roof, along the south and the west lies a bank; over the lake it has washed down, and stones and turf where a length of its wall has slumped. It is ground like any other: it is laid
//! before `settle` and before anything grows, and feet, sight and grass know no difference.

use crate::land::{YARD, lumps, smooth};
use crate::map::*;

/// The walls earth lies against, their outsides: left, top, right, bottom. The yard, and the gatehouse behind it.
const AGAINST: [(f32, f32, f32, f32); 2] = [(47., 43., 65., 58.), (51., 37., 61., 44.)];
/// Where somebody comes out, or would: level with the yard. Before the cracked stones, the statue and the lean-to's open side.
pub const CLEAR: [(f32, f32, f32, f32); 3] = [(43., 48.5, 47., 51.5), (65., 51., 71., 54.), (55.5, 59., 59., 61.5)];
/// The middle of the length of wall that came down.
pub const SLUMP: (f32, f32) = (51.5, 57.5);
/// How high it lies on the wall, over the yard's level: a bank, and what the hill to the north has more.
const BANK: f32 = 0.9;
const HILL: f32 = 1.;
/// How steeply, where it is steepest, and how it runs out at its foot.
const STEEP: f32 = 0.27;
const FLARE: f32 = 1.35;

fn off(at: (f32, f32), b: (f32, f32, f32, f32)) -> f32 { (b.0 - at.0).max(at.0 - b.2).max(0.).hypot((b.1 - at.1).max(at.1 - b.3).max(0.)) }

/// How much earth lies on the ground there.
pub fn lies(seed: u32, x: i32, y: i32) -> f32 {
    let at = (x as f32 + 0.5, y as f32 + 0.5);
    let wall = AGAINST.iter().map(|b| off(at, *b)).fold(f32::MAX, f32::min) - 0.5;
    if wall > 12. { return 0.; }
    let north = smooth((50. - at.1) / 9.);
    let fan = smooth(1. - (at.0 - SLUMP.0).hypot(at.1 - SLUMP.1) / 4.5);
    let most = BANK + HILL * north + 0.4 * fan + 0.7 * (lumps(seed ^ 21, x, y, 6.) - 0.5);
    let wide = most * FLARE / STEEP;
    let h = most * (1. - wall.max(0.) / wide).max(0.).powf(FLARE);
    // Nobody is shut in or out by it: it comes down to where they go.
    let way = CLEAR.iter().map(|b| off(at, *b)).fold(f32::MAX, f32::min) - 0.5;
    let (free, soft) = (0.3 * way.max(0.), 0.25);
    let k = (0.5 + 0.5 * (free - h) / soft).clamp(0., 1.);
    (free + (h - free) * k - soft * k * (1. - k)).max(0.)
}

/// How far south of there somebody walks who will not go over the bank. The roads were there before it, and have moved.
pub fn round(seed: u32, x: i32, y: i32) -> i32 { if y < YARD.1 + YARD.3 { return 0; } (0..6).find(|k| lies(seed, x, y + k) < 0.5).unwrap_or(0) }

/// Lengths of the yard's wall that are down by so much, over so many tiles: undermined, struck, and let go by the frost.
const WORN: [((f32, f32), f32, f32); 4] = [(SLUMP, 2.4, 1.2), ((64.5, 46.), 2.6, 0.6), ((47.5, 54.), 2.2, 0.5), ((49.5, 43.5), 1.8, 0.4)];
/// How much of the yard's wall is gone there, from its top down. What leans, leans more there.
pub fn gone(x: i32, y: i32) -> f32 {
    let at = (x as f32 + 0.5, y as f32 + 0.5);
    WORN.iter().map(|w| w.2 * smooth(1.25 - (at.0 - w.0.0).hypot(at.1 - w.0.1) / w.1)).fold(0., f32::max)
}
/// How high the yard's wall still is over the yard, in courses of a quarter. Of the stones along its top some are left, none whole.
pub fn top(seed: u32, x: i32, y: i32) -> f32 {
    let dice = |salt: u32| lumps(seed ^ salt, x, y, 1.);
    let gone = gone(x, y);
    let stone = if (x + y) % 2 == 0 && gone < 0.12 && dice(22) > 0.3 { 0.25 + 0.4 * dice(23) } else { 0. };
    let rough = if gone > 0.1 { 0.35 * (dice(24) - 0.5) } else { 0. };
    ((2.75 - gone + stone + rough) * 4.).round() / 4.
}

impl Floor {
    /// Lays it on the ground that is there.
    pub(crate) fn heap_earth(&mut self) {
        for y in YARD.1 - 20..YARD.1 + YARD.3 + 14 { for x in YARD.0 - 14..YARD.0 + YARD.2 + 14 {
            let i = (y * self.w + x) as usize;
            if self.slopes(i) { self.ground[i] += lies(self.seed, x, y); }
        } }
    }
    /// What fell out of the wall lies on the slope below it, and a stone here and there along its foot.
    pub(crate) fn strew(&mut self) {
        for (k, (x, y)) in [(50.4, 58.4), (51.7, 58.7), (53.1, 58.5), (52.4, 59.8), (50.9, 60.1), (65.6, 45.6), (66.3, 47.2), (46.4, 54.6), (48.7, 42.3)].into_iter().enumerate() {
            let i = self.idx(x, y);
            if !self.slopes(i) { continue; }
            let room = self.room_at[i].max(0) as usize;
            let t = self.add_thing(ThingKind::Rubble, x, y, room);
            (t.v, t.face) = (k as u8, k as f32 * 2.4);
        }
    }
}
