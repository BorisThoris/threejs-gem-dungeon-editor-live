//! What people grew, up in the land: drawn by hand like the rest of it (`land.rs`), a tile to a letter, and laid on whatever ground
//! there is. Walls follow the lie of it, beds are earth somebody has turned, and what grows in them is a thing like any other:
//! it is cut, it burns, it falls (`gem_matter::garden`). Flowers of the open are no things but grass (`green`), in drifts.

use crate::building::Weak;
use crate::land::{HIGHEST, SKY, Soil, Spot, dice_for, lumps};
use crate::map::*;
use crate::tuning::{building::WALL_STANDS, garden::*};
use std::f32::consts::FRAC_PI_2;

/// The walled garden by the village. North is up. `#` wall, `x` the same but cracked through, `A` the way in under an arch, `.` path,
/// `=` a bed with nothing in it now, `'` grass; the rest is `planted`.
const KITCHEN: [&str; 9] = [
    "#############",
    "#t=t=sss=t=t#",
    "#...........#",
    "#.cccc.hhhh.#",
    "#.ccc=.hhhh.#",
    "#.....w.....x",
    "#.b=b=.c=cc.#",
    "#.=b=b.ssss.#",
    "######A######",
];
/// Where its north-west corner is.
pub const KITCHEN_AT: (i32, i32) = (73, 59);
/// Fruit trees in rows, and nobody to mow under them: `a` a tree, `k` what is left of one, `g` one that lies there.
const ORCHARD: [&str; 11] = [
    "           ",
    " a  a  a  a",
    "           ",
    "           ",
    " a  k  a  a",
    "           ",
    "           ",
    " a  a  g  a",
    "           ",
    "           ",
    " a  a  a   ",
];
pub const ORCHARD_AT: (i32, i32) = (60, 64);
/// What somebody laid out to walk round in, and nobody has clipped since: `H` hedge, `r` roses, `,` paving, `o` the rim of a dry
/// fountain and `F` what stood in the middle of it, `S` somebody of stone.
const FORMAL: [&str; 11] = [
    "HHHHHHHSHHHHHHH",
    "H,,,,,,,,,,,,,H",
    "H,HHHH,,,HHHH,H",
    "H,Hrr',,,'rrH,H",
    "H,Hr',ooo,'rH,H",
    "H,,,,,oFo,,,,,,",
    "H,Hr',ooo,'rH,H",
    "H,Hrr',,,'rrH,H",
    "H,HH'H,,,H'HH,H",
    "H,,,,,,,,,,,,,H",
    "HHHHH',,,HHHHHH",
];
pub const FORMAL_AT: (i32, i32) = (27, 69);
/// All of them, and whose ground each is on.
const PLOTS: [((i32, i32), &[&str], Spot); 3] = [(KITCHEN_AT, &KITCHEN, Spot::Village), (ORCHARD_AT, &ORCHARD, Spot::Meadow), (FORMAL_AT, &FORMAL, Spot::Wood)];
/// The middle of the well, which everybody comes to, and of the way in.
pub const WELL: (f32, f32) = (KITCHEN_AT.0 as f32 + 6.5, KITCHEN_AT.1 as f32 + 5.5);
pub const GATE: (f32, f32) = (KITCHEN_AT.0 as f32 + 6.5, KITCHEN_AT.1 as f32 + 8.5);

/// Where the way from it meets the road.
const ROAD: (f32, f32) = (71.5, 68.8);

/// The meadow: its middle and how far it goes each way.
pub const MEADOW: (f32, f32, f32, f32) = (38.5, 49., 8., 10.);

/// What a letter stands for, and which way it looks.
fn planted(c: u8) -> Option<(ThingKind, f32)> {
    use ThingKind::*;
    Some(match c { b'c' => (Cabbage, 0.), b'h' => (Herbs, 0.), b's' => (Sunflower, FRAC_PI_2), b'b' => (Beans, 0.), b't' => (Trellis, FRAC_PI_2), b'w' => (Well, FRAC_PI_2), b'A' => (Wicket, FRAC_PI_2),
        b'a' => (Apple, 0.), b'k' => (Stump, 0.), b'g' => (Log, 0.6), b'H' => (Hedge, 0.), b'r' => (Rose, 0.), b'F' => (Fountain, FRAC_PI_2), b'S' => (Statue, FRAC_PI_2), _ => return None })
}
/// What people planted or built to grow something by.
pub fn is_garden(k: ThingKind) -> bool { use ThingKind::*; matches!(k, Apple | Hedge | Cabbage | Herbs | Sunflower | Beans | Trellis | Well | Rose | Fountain | Wicket) }
/// Whether one can walk through it.
pub fn is_low(k: ThingKind) -> bool { use ThingKind::*; matches!(k, Cabbage | Herbs | Sunflower | Beans | Trellis | Rose | Wicket) }

fn tiles() -> impl Iterator<Item = (i32, i32, u8, Spot)> { PLOTS.into_iter().flat_map(|(at, rows, spot)| rows.iter().enumerate().flat_map(move |(y, row)| row.bytes().enumerate().map(move |(x, c)| (at.0 + x as i32, at.1 + y as i32, c, spot)))) }
/// Whether what stands there is a garden's wall, which is of stone wherever it is.
pub(crate) fn walled(x: i32, y: i32) -> bool { let (a, b) = (x - KITCHEN_AT.0, y - KITCHEN_AT.1); (0..13).contains(&a) && (0..9).contains(&b) }

/// How far inside the meadow, 0 at its edge and 1 in its middle.
fn within_meadow(seed: u32, x: i32, y: i32) -> f32 {
    let (dx, dy) = ((x as f32 + 0.5 - MEADOW.0) / MEADOW.2, (y as f32 + 0.5 - MEADOW.1) / MEADOW.3);
    1. - dx.hypot(dy) + (lumps(seed ^ 0x3d1, x, y, 4.) - 0.5) * 0.5
}
/// Which flowers stand here, if any do: one kind to a drift, and drifts lie along the hill with plain grass between them. 0 to 1
/// is how thick they are.
pub fn drift(seed: u32, x: i32, y: i32) -> Option<(u8, f32)> {
    let edge = within_meadow(seed, x, y);
    if edge <= 0. { return None; }
    // Long lumps, a little aslant.
    let (a, b) = (y + x / 2, x * 2 - y / 2);
    let mut best = (0, 0.);
    for k in 0..DRIFTS { let v = lumps(seed ^ 0x3e0 ^ k as u32, a, b, 7.); if v > best.1 { best = (k, v); } }
    let thick = ((best.1 - 0.5) * 4.).min(edge * 3.).clamp(0., 1.);
    (thick > 0.1).then_some((best.0, thick))
}

/// How many grains of a whole figure hang on nothing: for whoever draws a new one.
pub fn adrift(f: gem_matter::Figure) -> usize { crate::ether::Body::of(f, false, 0).adrift(f) }

impl Floor {
    /// Walls, paths and beds, before the ground settles.
    pub(crate) fn lay_gardens(&mut self) {
        let mut rng = dice_for("garden");
        for (x, y, c, spot) in tiles() {
            let i = (y * self.w + x) as usize;
            // Whoever built it took away what rock there was.
            if self.tiles[i] == Tile::Wall && self.soil[i] == Soil::Rock { (self.tiles[i], self.flags[i], self.ceil[i], self.room_at[i]) = (Tile::Floor, 0, SKY, spot as i16); }
            if !self.tiles[i].open() || self.ceil[i] < SKY { continue; }
            let g = self.ground[i];
            match c {
                // A course is gone here and there.
                b'#' | b'x' => { let top = (g + WALL_H - if c == b'x' { 0.5 } else if rng.chance(0.2) { 0.25 } else { 0. }).min(HIGHEST); self.wall(x, y, g - 0.5, top); }
                b'A' => { let room = self.room_at[i]; self.plot(x, y, spot, g, g + ARCH_H); (self.over[i], self.room_at[i]) = (g + ARCH_H + 0.5, room); }
                b'o' => { self.wall(x, y, g - 0.5, g + RIM_H); self.flags[i] = SOLID; }
                // Grass has come up between a good many of the stones.
                b',' if rng.chance(0.7) => self.soil[i] = Soil::Built,
                b'F' => self.soil[i] = Soil::Built,
                b'.' | b'w' => self.soil[i] = Soil::Path,
                b'\'' | b',' | b' ' | b'a' | b'k' | b'g' | b'H' | b'S' => self.soil[i] = Soil::Meadow,
                _ => self.soil[i] = Soil::Bed,
            }
        }
        // From its gate to the road.
        for k in 0..=40 {
            let t = k as f32 / 40.;
            let i = self.idx(GATE.0 + (ROAD.0 - GATE.0) * t, GATE.1 + 1. + (ROAD.1 - GATE.1 - 1.) * t);
            if self.tiles[i] == Tile::Floor && self.ceil[i] >= SKY && self.soil[i] != Soil::Built { self.soil[i] = Soil::Path; }
        }
        // The wood was kept off the meadow.
        for i in 0..self.soil.len() { if self.soil[i] == Soil::Wood && within_meadow(self.seed, i as i32 % self.w, i as i32 / self.w) > 0. { self.soil[i] = Soil::Meadow; } }
    }
    /// What grows in them, before anything grows wild.
    pub(crate) fn plant_gardens(&mut self) {
        let mut rng = dice_for("beds");
        for (x, y, c, _) in tiles() {
            let Some((kind, face)) = planted(c) else { continue };
            let i = (y * self.w + x) as usize;
            if self.tiles[i] != Tile::Floor || self.flags[i] & SOLID != 0 { continue; }
            // What leans on a wall stands right at it.
            let (off, turn) = match kind { ThingKind::Trellis => (-0.38, 0.), ThingKind::Well | ThingKind::Wicket | ThingKind::Statue | ThingKind::Fountain | ThingKind::Log => (0., 0.), ThingKind::Hedge => (0., 0.03 * (rng.unit() - 0.5)),
                // Nobody measured them out twice.
                ThingKind::Apple => ((rng.unit() - 0.5) * 0.5, rng.unit() * std::f32::consts::TAU), ThingKind::Sunflower => (0., rng.unit() - 0.5), _ => (0., rng.unit() * std::f32::consts::TAU) };
            let room = self.room_at[i].max(0) as usize;
            self.add_thing(kind, x as f32 + 0.5, y as f32 + 0.5 + off, room).face = face + turn;
        }
    }
    /// Where a garden's wall will not last.
    pub(crate) fn garden_cracked(&self) -> impl Iterator<Item = Weak> + '_ {
        tiles().filter(|t| t.2 == b'x').map(|(x, y, _, _)| { let i = (y * self.w + x) as usize; Weak { x, y, room: self.room_at[i - 1], ground: self.ground[i - 1], left: WALL_STANDS } })
    }
}
