//! The local ground of the Ether Channel. Its slabs and gaps belong to a separate view of the world.

use crate::data::Delver;
use crate::land::{SKY, Soil};
use crate::map::{self, Biome, Room, RoomKind, Tile, SOLID};
use crate::places::PlaceId;
use crate::sky::Sky;
use crate::state::World;

pub const SEED: u32 = 0x4554_4852;
pub const START: (f32, f32) = (16., 26.);
pub const YAW: f32 = -std::f32::consts::FRAC_PI_2;
pub const X_BOUNDS: (f32, f32) = (3., 29.);
pub const Y_BOUNDS: (f32, f32) = (3., 31.);
pub const FLIGHT_HEIGHT: f32 = 3.;

const W: i32 = 33;
const H: i32 = 35;
const DEPTH: u32 = 1;

fn platform(x: i32, y: i32) -> bool {
    let cut = |cx: i32, cy: i32, wide: i32, long: i32, corner: i32| {
        let (dx, dy) = ((x - cx).abs(), (y - cy).abs());
        dx <= wide && dy <= long && dx + dy <= wide + long - corner
    };
    let gallery = |cx| {
        (cx - 1..=cx + 1).contains(&x) && (8..=21).contains(&y)
            || [8, 12, 16, 20].into_iter().any(|row| cut(cx, row, 3, 1, 1))
    };
    cut(16, 25, 6, 4, 2) // The courtyard crossing.
        || cut(16, 29, 2, 1, 1)
        || (15..=17).contains(&x) && (7..=24).contains(&y)
        || cut(16, 7, 5, 3, 2)
        || gallery(8) || gallery(24)
        || (8..=24).contains(&x) && (14..=16).contains(&y)
}

/// A local view for crossing the Ether. The Channel's camera is moved by the caller. The sky is that of the home one comes from, and
/// whoever comes from none has the plane's own.
pub fn world(delver: Delver, home: Option<&Sky>) -> World {
    let room = Room { id: 0, kind: RoomKind::Start, cx: 16, cy: 17, x: 5, y: 4, w: 23, h: 27, dist: 0, biome: Biome::Stone,
        links: vec![], name: "The Ether Channel", visited: false, charted: false, marked: false, felt: false };
    let mut floor = map::blank(SEED, DEPTH, W, H, vec![room]);
    (floor.start, floor.exit, floor.toll) = (START, START, 0);
    floor.place = PlaceId(u16::MAX);
    floor.ceil.fill(SKY);
    floor.soil = vec![Soil::Built; floor.tiles.len()];
    floor.flags.fill(SOLID);
    for y in 0..H { for x in 0..W {
        if !platform(x, y) { continue; }
        let i = (y * W + x) as usize;
        (floor.tiles[i], floor.flags[i], floor.room_at[i]) = (Tile::Floor, 0, 0);
    } }
    let mut here = World::arriving(SEED, delver, floor);
    here.depth = DEPTH;
    here.sim.lab = true;
    if let Some(home) = home { here.sky = home.clone(); }
    here.sky.on = true;
    here.sets_down(START.0, START.1);
    here.player.room = here.floor.room_of(START.0, START.1);
    (here.player.face, here.player.lamp_up, here.player.raise) = (YAW, false, 0.);
    here
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crossing_and_galleries_stand_over_void() {
        let w = world(Delver::ALL[0], None);
        let floor = &w.floor;
        for (x, y) in [START, (16., 29.3), (8., 20.7), (24., 20.7), (12., 24.), (20., 24.)] {
            assert!(floor.tile(x, y).open(), "station over void at {x}, {y}");
        }
        for x in [6., 10., 22., 26.] { for y in [8., 12., 16.] {
            assert!(floor.tile(x, y).open(), "sign over void at {x}, {y}");
        } }
        for x in [12., 20.] { for y in [10., 19.] { assert_eq!(floor.tile(x, y), Tile::Void); } }
    }

    #[test]
    fn the_stars_over_the_plane_are_those_of_the_home_one_left() {
        let mut home = World::above(7, Delver::ALL[0]);
        home.sky.heavens.gone = vec![4000, 9000];
        let there = world(Delver::ALL[0], Some(&home.sky));
        assert!(there.sky.on);
        assert_eq!((there.sky.seed, &there.sky.heavens.gone, there.hour()), (home.sky.seed, &home.sky.heavens.gone, home.hour()));
        let own = world(Delver::ALL[0], None);
        assert!(own.sky.on && own.sky.seed != home.sky.seed);
    }
}
