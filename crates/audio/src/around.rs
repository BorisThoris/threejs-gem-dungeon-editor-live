//! What answers a sound: every room the ears are joined to by an open way, each by how much air is in it and how far one
//! would walk to it. So a great hall is heard round the corner before it is seen, and a shut door takes it away.

use crate::scene::Room;
use gem_core::map::Floor;
use gem_core::nav::{FAR, Field};
use gem_core::places::Which;

/// Out of doors nothing stays: what comes back off a wall or a crag does so once, and that is not for the hall to say.
pub const OPEN: Room = Room { t60: 0.5, damp: 1800., wet: 0., low: 0.5 };
/// Every so many tiles of the way take all but a third of an answer.
const FADES: f32 = 5.;
/// The most a sky counts for, in tiles: it is endless, and gives nothing back.
const SKY: f32 = 160.;
/// How high an ordinary room is: one of these answers by its floor alone.
const HIGH: f32 = 3.;

/// Room by room: tiles with a roof, the sum of how high it is over them, and the shortest way to one.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Part { n: f32, high: f32, way: u16 }
const NONE: Part = Part { n: 0., high: 0., way: FAR };

/// How much air every room has, and the sky after the last of them. It is added up again when anything about the floor is otherwise: the
/// name it goes by, what has been opened, or the blocks of its walls. All of it, from nothing and in the same order, so that no sum drifts.
#[derive(Default)]
pub struct Air { of: Option<(Which, usize, u32)>, parts: Vec<Part>, /// Every tile that counts, and for which of them.
    tiles: Vec<(u32, u32)> }
impl Air {
    fn looks(&mut self, f: &Floor) {
        let of = Some((f.which(), f.opened.len(), f.walls.rev));
        if self.of == of { return; }
        let (rooms, land) = (f.rooms.len(), f.is_land());
        self.of = of;
        self.tiles.clear();
        self.parts.clear();
        self.parts.resize(rooms + 1, NONE);
        for i in 0..f.tiles.len() {
            let Ok(r) = usize::try_from(f.room_at[i]) else { continue };
            if r >= rooms || !f.tiles[i].open() { continue; }
            let open = land && f.ceil[i] >= gem_core::land::SKY;
            let k = if open { rooms } else { r };
            let p = &mut self.parts[k];
            (p.n, p.high) = (p.n + 1., p.high + if open { 0. } else { f.ceil[i] - f.ground[i] });
            self.tiles.push((i as u32, k as u32));
        }
    }
    /// Every room, and the sky, with the way there as it is now.
    fn parts(&mut self, f: &Floor, walk: &Field) -> (&[Part], Part) {
        self.looks(f);
        for p in &mut self.parts { p.way = FAR; }
        for (i, k) in &self.tiles { if let Some(d) = walk.d.get(*i as usize) { let p = &mut self.parts[*k as usize]; p.way = p.way.min(*d); } }
        self.parts.split_last().map_or((&[], NONE), |(sky, parts)| (parts, *sky))
    }
}

/// `says` is what each room answers by itself (`answers::rooms`). `walk` was flooded from the ears; `inside` is the room they are in, for where nobody can walk to anything.
pub fn around(air: &mut Air, f: &Floor, walk: &Field, inside: Option<usize>, says: &[Room]) -> Room {
    let land = f.is_land();
    let (parts, sky) = air.parts(f, walk);
    let (mut all, mut sum) = (0., Room { t60: 0., damp: 0., wet: 0., low: 0. });
    let mut add = |k: f32, r: Room| { all += k; sum.t60 += k * r.t60; sum.damp += k * r.damp; sum.wet += k * r.wet; sum.low += k * r.low; };
    let fade = |way: u16| (-(way as f32) / FADES).exp();
    for ((r, p), says) in f.rooms.iter().zip(parts).zip(says).filter(|((_, p), _)| p.way != FAR) {
        // Below ground a room is as large as its walls stand apart, whatever is in it.
        let area = if land { p.n } else { (r.w * r.h) as f32 } * (p.high / p.n / HIGH).max(0.3);
        add(area * fade(p.way), *says);
    }
    if sky.way != FAR { add(sky.n.min(SKY) * fade(sky.way), OPEN); }
    if all > 0. { return Room { t60: sum.t60 / all, damp: sum.damp / all, wet: sum.wet / all, low: sum.low / all }; }
    inside.and_then(|i| says.get(i)).copied().unwrap_or(OPEN)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::{data::Delver, map::{Biome, OPAQUE}, past::Past, state::World, Input};
    /// With every room added up from nothing.
    fn anew(f: &Floor, walk: &Field, inside: Option<usize>, says: &[Room]) -> Room {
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

    /// One pair of ears through everything that has happened. How often they had to add up, and what they last heard.
    #[derive(Default)]
    struct Heard { air: Air, sums: u32, last: [u32; 4] }
    impl Heard {
        /// From where the player stands, and from a few places more.
        fn same(&mut self, w: &World, what: &str) -> bool {
            let (f, was) = (&w.floor, self.air.of);
            let deaf: Vec<bool> = f.flags.iter().map(|g| g & OPAQUE != 0).collect();
            let says: Vec<Room> = (0..f.rooms.len()).map(|r| Room { t60: 0.3 + r as f32 * 0.37, damp: 900. + r as f32 * 310., wet: 0.1 + r as f32 * 0.07, low: 0.2 + r as f32 * 0.03 }).collect();
            let open: Vec<usize> = (0..f.tiles.len()).filter(|i| f.tiles[*i].open()).collect();
            let from = [(w.player.x, w.player.y)].into_iter().chain((0..6).map(|k| { let i = open[k * (open.len() - 1) / 5]; ((i as i32 % f.w) as f32 + 0.5, (i as i32 / f.w) as f32 + 0.5) }));
            let mut walk = Field::plain(f);
            for (n, (x, y)) in from.enumerate() {
                walk.flood(x, y, &deaf, 44);
                let inside = usize::try_from(f.room_of(x, y)).ok();
                let bits = |r: Room| [r.t60, r.damp, r.wet, r.low].map(f32::to_bits);
                let (new, old) = (bits(around(&mut self.air, f, &walk, inside, &says)), bits(anew(f, &walk, inside, &says)));
                assert_eq!(new, old, "{what}, from {x} {y}");
                if n == 0 { self.last = new; }
            }
            self.sums += (self.air.of != was) as u32;
            self.air.of != was
        }
    }
    fn wait(w: &mut World, s: f32) { for _ in 0..(s * 60.) as u32 { w.player.lives = 9; w.step(&Input::default()); } }

    /// What is kept of the rooms is to the bit what adding them up each time gives, whatever has become of the floor.
    #[test]
    fn rooms_are_added_up_again_when_they_are_otherwise() {
        let mut h = Heard::default();
        // A real floor, walked about on, and its doors.
        let mut w = World::new(7, Delver::ALL[0]);
        assert!(h.same(&w, "a floor") && !h.same(&w, "the same floor"));
        // A generated passage can have a shut door at each end. Open every shut leaf
        // in turn and check the cache on each change, including the first one that admits another room.
        let mut heard = false;
        for door in &w.floor.doors {
            let at = (door.y * w.floor.w + door.x) as usize;
            if w.floor.flags[at] & OPAQUE == 0 { continue; }
            let step = if door.across { 1 } else { w.floor.w };
            let Some(beside) = [step, -step].into_iter().map(|k| (at as i32 + k) as usize).find(|j| w.floor.tiles[*j].open() && w.floor.flags[*j] & OPAQUE == 0) else { continue };
            (w.player.x, w.player.y) = ((beside as i32 % w.floor.w) as f32 + 0.5, (beside as i32 / w.floor.w) as f32 + 0.5);
            h.same(&w, "before a door");
            let shut = h.last;
            for (x, y) in door.tiles() { w.floor.flags[(y * w.floor.w + x) as usize] &= !OPAQUE; }
            assert!(!h.same(&w, "the door open"), "a door changes no room");
            heard |= h.last != shut;
        }
        assert!(heard, "one hears the next room through an open door");
        // The land, and back below.
        let land = World::above(7, Delver::ALL[0]);
        assert!(h.same(&land, "the land") && h.same(&w, "below again"));
        // A wall out by its blocks, and then one more over a gap that is open already.
        let mut w = World::lab_walls(5, Biome::Stone, 1);
        assert!(h.same(&w, "a wall"));
        let mut past = Past::default();
        for _ in 0..40 { past.keep(&w); wait(&mut w, 1. / 60.); }
        let had = w.floor.opened.len();
        w.lab_blocks_out(7, 8, 0., 1.6);
        wait(&mut w, 2.);
        assert!(w.floor.tile(7.5, 8.5).open() && w.floor.opened.len() > had);
        assert!(h.same(&w, "a gap in it"));
        let (opened, ceil) = (w.floor.opened.len(), w.floor.ceil[w.floor.idx(7.5, 8.5)]);
        w.lab_blocks_out(7, 8, 1.6, 9.);
        wait(&mut w, 2.);
        assert!(w.floor.opened.len() == opened && w.floor.ceil[w.floor.idx(7.5, 8.5)] > ceil, "only its roof is higher: {ceil}, {}", w.floor.ceil[w.floor.idx(7.5, 8.5)]);
        assert!(h.same(&w, "a stone out over it"));
        // Back to before all that, and another wall, so that as much has been opened.
        while past.back(&mut w) {}
        assert_eq!(w.floor.opened.len(), had);
        h.same(&w, "gone back");
        w.lab_blocks_out(7, 10, 0., 1.6);
        wait(&mut w, 2.);
        assert!(w.floor.tile(7.5, 10.5).open() && !w.floor.tile(7.5, 8.5).open());
        assert!(h.same(&w, "another gap"));
        // Written down and read again.
        let mut again = World::save_unpack(&w.save_pack()).0.expect("a world");
        again.floor.comes_after(&w.floor);
        assert!(h.same(&again, "read again"));
        // A roof that has lost what bore it.
        let mut w = World::lab(5);
        w.mobs.clear();
        wait(&mut w, 0.1);
        let v = [(6.5, 5.5), (12.5, 5.5), (6.5, 9.5), (12.5, 9.5)].map(|p| w.lab_pillar(p.0, p.1));
        (w.player.x, w.player.y) = (3.5, 11.5);
        h.same(&w, "a hall");
        w.lab_give(v[0]);
        wait(&mut w, 7.);
        assert!(!w.building.fallen.is_empty());
        assert!(h.same(&w, "a bay down"));
        assert!(h.sums >= 10, "{}", h.sums);
    }
}
