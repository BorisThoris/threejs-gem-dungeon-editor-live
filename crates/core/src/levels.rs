//! Halls with more than one level: a gallery along the walls, a sunken floor, and flights of steps between them.

use crate::heights::*;
use crate::map::*;
use crate::state::*;

/// How many steps lie in one tile of a flight.
pub const STEPS_A_TILE: u8 = 2;
/// How much lower the sunken floor of the trial hall is, and how high its roof.
pub const SUNK: f32 = 1.5;
const ROOF: f32 = 6.5;
/// Inside its walls the trial hall is so wide and so deep, and begins there.
pub const HALL: (i32, i32) = (21, 17);
const EDGE: i32 = 2;

impl Floor {
    /// A flight of steps `wide` tiles broad: its foot is at `foot`, it climbs along `WAYS[up]` from `low`, and spreads to the
    /// east or the south. Says how many tiles long it is.
    pub fn lay_flight(&mut self, foot: (i32, i32), up: u8, wide: i32, low: f32, high: f32) -> i32 {
        let (d, a_tile) = (WAYS[up as usize], STEPS_A_TILE as f32 * RISER);
        let long = ((high - low) / a_tile).round() as i32;
        let side = (d.1.abs(), d.0.abs());
        for k in 0..long { for s in 0..wide {
            let (x, y) = (foot.0 + d.0 * k + side.0 * s, foot.1 + d.1 * k + side.1 * s);
            self.lay_steps((y * self.w + x) as usize, Steps { up, n: STEPS_A_TILE }, low + k as f32 * a_tile);
        } }
        long
    }

    /// The trial hall. A gallery runs along the north wall and down the west one, a storey up; a flight climbs to each end of it.
    /// The middle is sunken, with one flight into it from the south.
    pub fn lab_levels(seed: u32) -> Floor {
        let (w, h) = HALL;
        let room = Room { id: 0, kind: RoomKind::Start, cx: 0, cy: 0, x: EDGE, y: EDGE, w, h, dist: 0, biome: Biome::Stone, links: vec![], name: "The Hall of Levels", visited: false, charted: false, marked: false, felt: false };
        let mut f = blank(seed, 1, w + EDGE * 2, h + EDGE * 2, vec![room]);
        let start = (EDGE as f32 + 10.5, EDGE as f32 + 15.5);
        (f.start, f.exit, f.toll) = (start, start, 0);
        for y in EDGE..EDGE + h { for x in EDGE..EDGE + w { let i = (y * f.w + x) as usize; f.tiles[i] = Tile::Floor; f.room_at[i] = 0; } }
        f.wall_up();
        crate::delve::clad(&mut f);
        f.things.clear();
        for i in 0..f.flags.len() { if f.tiles[i].open() { f.flags[i] = 0; } }
        f.tall = true;
        f.ceil.fill(ROOF);
        for y in 0..h { for x in 0..w {
            let i = ((y + EDGE) * f.w + x + EDGE) as usize;
            f.ground[i] = if y < 3 || x < 3 && y < 11 { STOREY } else if (7..16).contains(&x) && (6..14).contains(&y) { -SUNK } else { 0. };
        } }
        f.lay_flight((EDGE, EDGE + 15), 3, 2, 0., STOREY);
        f.lay_flight((EDGE + 19, EDGE + 7), 3, 2, 0., STOREY);
        f.lay_flight((EDGE + 10, EDGE + 11), 2, 3, -SUNK, 0.);
        // A balcony of stone out of the north gallery, and planks from the west one over the hollow to a block of rock. That can
        // be got to by them alone.
        for x in 8..13 { let i = ((3 + EDGE) * f.w + x + EDGE) as usize; f.lay_deck(i, STOREY, gem_matter::Stuff::Stone, 1); }
        for x in 16..18 { let i = ((8 + EDGE) * f.w + x + EDGE) as usize; f.ground[i] = STOREY; }
        for x in 3..16 { f.lay_boards(x + EDGE, 8 + EDGE, STOREY, 2); }
        let at = |x: f32, y: f32| (x + EDGE as f32, y + EDGE as f32);
        for (x, y) in [(6.5, 5.5), (16.5, 5.5), (4.5, 1.5), (17.5, 15.5)] { let p = at(x, y); f.add_thing(ThingKind::Brazier, p.0, p.1, 0).on = true; }
        for (x, y) in [(8.5, 7.5), (14.5, 12.5), (11.5, 0.5)] { let p = at(x, y); f.add_thing(ThingKind::Crate, p.0, p.1, 0); }
        f
    }
}

impl World {
    pub fn lab_levels(seed: u32) -> World {
        let mut w = World::lab_on(Floor::lab_levels(seed));
        (w.player.lives, w.player.max_lives, w.player.charges, w.player.face) = (9, 9, 12, -std::f32::consts::FRAC_PI_2);
        w.player.weapons = crate::data::Weapon::MADE.to_vec();
        w.sim.checkpoint.clear();
        w
    }
    /// Takes one tile of a deck away.
    pub fn lab_undeck(&mut self, x: f32, y: f32) { let i = self.floor.idx(x, y); self.deck_breaks(i); }
    /// The floor has been changed by hand.
    pub fn lab_relaid(&mut self) { self.sim.dirty = true; }
    /// Sets the player down somewhere, on the ground there.
    pub fn lab_stand(&mut self, x: f32, y: f32) {
        let z = self.floor.ground_at(x, y);
        let p = &mut self.player;
        (p.x, p.y, p.px, p.py, p.z, p.pz, p.vx, p.vy, p.vz, p.stood) = (x, y, x, y, z, z, 0., 0., 0., (x, y));
        p.motion = Default::default();
    }
}
