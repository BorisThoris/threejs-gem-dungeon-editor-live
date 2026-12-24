//! A piece of open ground to try the weather, plants and animals on: a dell with a pond, a shed with a roof on it, and nothing
//! over the rest. Only for the lab; the place people walk about in is drawn elsewhere.

use crate::map::*;
use crate::sky::Weather;
use crate::state::*;
use crate::land::{SKY, Soil};

pub const SIDE: i32 = 44;
/// The middle of the pond, the lowest of the dell, the middle of the shed, and where one stands to begin with.
pub const POND: (f32, f32) = (31.5, 15.5);
pub const DELL: (f32, f32) = (14.5, 28.5);
pub const SHED: (f32, f32) = (9.5, 9.5);
pub const STAND: (f32, f32) = (22.5, 32.5);

impl Floor {
    pub fn glade(seed: u32) -> Floor {
        let n = SIDE;
        let room = Room { id: 0, kind: RoomKind::Start, cx: 0, cy: 0, x: 2, y: 2, w: n - 4, h: n - 4, dist: 0, biome: Biome::Moss, links: vec![], name: "The Glade", visited: false, charted: false, marked: false, felt: false };
        let mut f = blank(seed, 0, n, n, vec![room]);
        (f.over, f.soil) = (vec![0.; f.tiles.len()], vec![Soil::Meadow; f.tiles.len()]);
        (f.start, f.exit, f.toll) = (STAND, STAND, 0);
        let away = |x: i32, y: i32, p: (f32, f32)| (x as f32 + 0.5 - p.0).hypot(y as f32 + 0.5 - p.1);
        for y in 2..n - 2 { for x in 2..n - 2 {
            let i = (y * n + x) as usize;
            f.tiles[i] = if away(x, y, POND) < 4.2 + (x as f32 * 1.3).sin() * 0.7 { Tile::Water } else { Tile::Floor };
            f.room_at[i] = 0;
        } }
        // The shed: walls on three sides.
        for y in 7..=12 { for x in 6..=13 { let i = (y * n + x) as usize; if y == 7 || x == 6 || x == 13 { f.tiles[i] = Tile::Wall; f.room_at[i] = -1; } } }
        f.wall_up();
        for y in 0..n { for x in 0..n {
            let i = (y * n + x) as usize;
            let roof = (8..=12).contains(&y) && (7..=12).contains(&x);
            f.ceil[i] = if roof { 2.6 } else if f.tiles[i].open() { SKY } else { 3. };
            if roof { (f.over[i], f.soil[i]) = (3., Soil::Built); }
            // It rises to the edges and sinks to the dell, a step at a time.
            let h = 0.5 * ((away(x, y, DELL) - 7.) / 9.).clamp(-1., 1.) + if away(x, y, POND) < 5.5 { -0.25 } else { 0. };
            f.ground[i] = if roof { 0.25 } else { (h * 8.).round() / 8. };
        } }
        for i in 0..f.flags.len() { if f.tiles[i].open() { f.flags[i] = 0; } }
        f
    }
    /// The same with a wood round it.
    pub fn grove(seed: u32) -> Floor {
        let mut f = Floor::glade(seed);
        f.plant(seed, 0.3, |x, y| { let d = (x - STAND.0).hypot(y - STAND.1); if d < 6. { 0. } else { Floor::woods(seed)(x, y) } });
        f
    }
}
impl World {
    /// The glade, in whatever weather is wanted, with nobody in it.
    pub fn lab_glade(seed: u32, w: Weather) -> World {
        let mut g = World::new(seed, crate::data::Delver::ALL[0]);
        g.depth = 0;
        g.open(Floor::glade(seed));
        g.sim.lab = true;
        g.sky.fix(Some(w));
        g.mobs.clear();
        (g.player.lives, g.player.max_lives, g.player.charges) = (9, 9, 12);
        g.player.weapons = crate::data::Weapon::MADE.to_vec();
        g.player.face = -std::f32::consts::FRAC_PI_2;
        g.sim.checkpoint.clear();
        g
    }
    /// The same with trees in it.
    pub fn lab_grove(seed: u32, w: Weather) -> World {
        let mut g = World::lab_glade(seed, w);
        g.open(Floor::grove(seed));
        g.mobs.clear();
        g.player.face = -std::f32::consts::FRAC_PI_2;
        g
    }
    pub fn lab_bolt(&mut self, x: f32, y: f32) { self.sky_bolt(x, y); }
}
