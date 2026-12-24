//! What a place gives back of a sound: how long each band of it lasts, how much there is of it, and the six faces that answer first.
//! Worked out from what the faces are made of and how large they are, with doors open or shut, by Sabine's rule in Eyring's form.
//!
//! `Answer` and `Echo` are as the way of sound (`gem_core::soundway`) will give them; until it does, `rooms` and `faces` stand in.

use crate::dsp::exp2;
use crate::scene::Room;
use gem_core::map::{Floor, OPAQUE, Tile};
use gem_core::props::stance;
use gem_core::{doors, groan::mostly, land::SKY, tread};
use gem_matter::swallows::{Bands, OPEN};
use gem_matter::{Stuff, plan};

/// One echo. late: seconds after the sound itself. from: its bearing in the world, in radians; none for the floor and the roof. left: the share of its strength.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Echo { pub late: f32, pub from: f32, pub left: Bands }
/// dies: seconds to fall 60 dB. much: how strong the tail is against the sound itself, one tile off. first: the soonest first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Answer { pub dies: Bands, pub much: f32, pub first: [Echo; 6] }

/// A tile in metres, and how fast sound goes.
pub const METRE: f32 = 1.2;
const SPEED: f32 = 343.;
/// What air takes of each band to the metre.
const AIR: Bands = [0.0003, 0.0011, 0.007];
/// True halls ring for six seconds, and steps in them run together: nothing gets past this.
const LONGEST: f32 = 3.5;
/// How far a face is looked for, in tiles.
const FAR: i32 = 24;

fn runs_at(f: &Floor, i: usize) -> Stuff { if f.tiles[i] == Tile::Water { Stuff::Water } else { tread::laid(f.built_at(i)).0 } }
/// What stands on the edge between an open tile and `j`: nothing to speak of if that is of the same room.
fn beside(f: &Floor, i: usize, j: usize) -> Option<Bands> {
    if f.door_at[j] >= 0 {
        if f.flags[j] & OPAQUE == 0 { return Some(OPEN); }
        return Some(f.doors.get(f.door_at[j] as usize).map_or(Stuff::Wood, |d| mostly(doors::figure(f, d))).swallows());
    }
    if !f.tiles[j].open() { return Some(tread::faced(f.built_at(i)).swallows()); }
    (f.room_at[j] != f.room_at[i]).then_some(OPEN)
}

/// Every room's own answer, by its place in `rooms`. `first` is left empty: that goes by where one stands.
pub fn rooms(f: &Floor) -> Vec<Answer> {
    // What is swallowed, faces altogether, and air, in square and cubic metres.
    let mut sums = vec![([0f32; 3], 0f32, 0f32); f.rooms.len()];
    let mut face = |r: usize, area: f32, a: Bands| { let s = &mut sums[r]; for k in 0..3 { s.0[k] += area * a[k]; } s.1 += area; };
    let (w, tile) = (f.w as usize, METRE * METRE);
    let room = |i: usize| usize::try_from(f.room_at[i]).ok().filter(|r| *r < f.rooms.len() && f.tiles[i].open() && f.door_at[i] < 0);
    let mut air = vec![0f32; f.rooms.len()];
    for i in w..f.tiles.len() - w {
        let Some(r) = room(i) else { continue };
        let sky = f.is_land() && f.ceil[i] >= SKY;
        let high = if sky { 3. } else { (f.ceil[i] - f.ground[i]).max(0.5) };
        air[r] += high * METRE * tile;
        face(r, tile, runs_at(f, i).swallows());
        face(r, tile, if sky { OPEN } else { tread::faced(f.built_at(i)).swallows() });
        for j in [i - 1, i + 1, i - w, i + w] { if let Some(a) = beside(f, i, j) { face(r, high * tile, a); } }
    }
    // What stands about, by what it is made of and how much of it there is to meet.
    for t in f.things.iter().filter(|t| !t.gone) {
        let (Some(r), Some((fig, _))) = (room(f.idx(t.x, t.y)), stance(t)) else { continue };
        let (wide, tall) = plan(fig).size;
        face(r, wide * tall * 3. * tile, mostly(fig).swallows());
    }
    for (s, a) in sums.iter_mut().zip(air) { s.2 = a; }
    sums.into_iter().map(|(kept, area, air)| {
        if area <= 0. || air <= 0. { return Answer { dies: [0.5; 3], much: 0.2, first: Default::default() }; }
        let dies = std::array::from_fn(|k| 0.161 * air / (-area * (1. - (kept[k] / area).min(0.95)).ln() + 4. * AIR[k] * air));
        // Four over what is swallowed is how strong what is everywhere stands against what comes straight, a metre off.
        Answer { dies, much: (4. * 4. * std::f32::consts::PI / kept[1].max(1.)).sqrt(), first: Default::default() }
    }).collect()
}

/// The six faces round a point: how late each gives a sound made there back, from where, and how much of it.
pub fn faces(f: &Floor, x: f32, y: f32) -> [Echo; 6] {
    let i = f.idx(x, y);
    let give = |tiles: f32, from: f32, a: Bands| { let path = 2. * tiles * METRE; Echo { late: path / SPEED, from, left: a.map(|a| (1. - a).max(0.).sqrt() / (1. + path)) } };
    let mut out = [Echo::default(); 6];
    if !f.tiles[i].open() { return out; }
    for (k, (dx, dy)) in [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().enumerate() {
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        let to = |n: i32| (cx + dx * n, cy + dy * n);
        let shut = (1..FAR).find(|n| { let (a, b) = to(*n); a < 0 || b < 0 || a >= f.w || b >= f.h || { let j = (b * f.w + a) as usize; !f.tiles[j].open() || f.flags[j] & OPAQUE != 0 } });
        let Some(n) = shut else { continue };
        let (a, b) = to(n - 1);
        let last = (b * f.w + a) as usize;
        let (ox, oy) = to(n);
        let next = (oy.clamp(0, f.h - 1) * f.w + ox.clamp(0, f.w - 1)) as usize;
        let off = match (dx, dy) { (1, _) => ox as f32 - x, (-1, _) => x - (ox + 1) as f32, (_, 1) => oy as f32 - y, _ => y - (oy + 1) as f32 };
        out[k] = give(off.max(0.1), (dy as f32).atan2(dx as f32), beside(f, last, next).unwrap_or_else(|| tread::faced(f.built_at(last)).swallows()));
    }
    // At the height of an ear.
    let ear = gem_core::tuning::EYE_H;
    out[4] = give(ear, f32::NAN, runs_at(f, i).swallows());
    if !(f.is_land() && f.ceil[i] >= SKY) { out[5] = give((f.ceil[i] - f.ground[i] - ear).max(0.2), f32::NAN, tread::faced(f.built_at(i)).swallows()); }
    out.sort_by(|a, b| (a.left == [0.; 3]).cmp(&(b.left == [0.; 3])).then(a.late.total_cmp(&b.late)));
    out
}

/// As the hall behind the ears is tuned.
pub fn tuned(a: &Answer) -> Room {
    let [low, mid, high] = a.dies.map(|t| LONGEST * (1. - (-t.max(0.05) / LONGEST).exp()));
    Room { t60: mid, damp: corner(mid, high), wet: (0.3 * a.much).clamp(0.08, 0.8), low }
}
/// Where walls that let 1 kHz last `mid` seconds and 4 kHz `high` begin to damp, for a tail that goes round every 43 ms.
fn corner(mid: f32, high: f32) -> f32 {
    let more = (60. * 0.0426 * (1. / high - 1. / mid)).max(0.02);
    (4000. / (exp2(more * 0.33219) - 1.).sqrt()).clamp(700., 14000.)
}
