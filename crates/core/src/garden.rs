//! People lay beds on either side of the way to water. The crop rotates with the seed.
//! Each plant stands on its own and can be cut, burnt or knocked over.

use gem_matter::same::Same;
use gem_matter::same::Alike;
use crate::building::Weak;
use crate::land::{H, HIGHEST, SKY, Soil, Spot, W, dice_for, lumps};
use crate::map::*;
use crate::tuning::{building::WALL_STANDS, garden::*};
use std::f32::consts::FRAC_PI_2;

/// Where its north-west corner is.
pub const KITCHEN_AT: (i32, i32) = (73, 59);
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
        _ => return None })
}
/// Where on its tile each plant of a kind stands: every one is a thing of its own, and is cut and burns by itself.
fn stands(k: ThingKind) -> &'static [(f32, f32)] {
    match k { ThingKind::Cabbage => &[(-0.24, -0.22), (0.25, -0.24), (-0.25, 0.26), (0.23, 0.23)], ThingKind::Herbs => &[(-0.22, -0.12), (0.24, -0.2), (0.04, 0.24)],
        ThingKind::Sunflower => &[(-0.25, 0.08), (0.22, -0.14), (0.12, 0.26)], ThingKind::Trellis => &[(0., -0.38)], _ => &[(0., 0.)] }
}
/// What people planted or built to grow something by.
pub fn is_garden(k: ThingKind) -> bool { use ThingKind::*; matches!(k, Cabbage | Herbs | Sunflower | Beans | Trellis | Well | Wicket) }
/// Whether one can walk through it.
pub fn is_low(k: ThingKind) -> bool { use ThingKind::*; matches!(k, Cabbage | Herbs | Sunflower | Beans | Trellis | Wicket) }

/// Keep the tall crops to the north and leave room for a barrow between beds.
/// Each plot carries one crop. A few plants fail on a different patch each year.
fn tiles(seed: u32) -> impl Iterator<Item = (i32, i32, u8, Spot)> {
    let mut rng = crate::rng::Rng::named(seed, "crop rotation");
    let mut crops = *b"chbs";
    rng.shuffle(&mut crops);
    let mut beds = [[b'.'; 13]; 9];
    let (a, b) = KITCHEN_AT;
    let (gate, well) = (GATE.0 as usize - a as usize, WELL.1 as usize - b as usize);
    let roof = beds.len() - 1;
    let end = beds[0].len() - 1;
    for (y, row) in beds.iter_mut().enumerate() {
        if y == 0 || y == roof { row.fill(b'#'); } else { row[0] = b'#'; row[end] = b'#'; }
    }
    beds[well][end] = b'x';
    beds[well][gate] = b'w';
    beds[roof][gate] = b'A';
    for side in [gate - 1, gate + 1] { beds[roof][side] = b'P'; }
    for (i, crop) in crops.into_iter().enumerate() {
        let x = if i % 2 == 0 { 2 } else { gate + 1 };
        let y = if i < 2 { well - 2 } else { well + 1 };
        let mut places: Vec<_> = (y..y + 2).flat_map(|j| (x..x + 4).map(move |k| (k, j))).collect();
        rng.shuffle(&mut places);
        let full = match crop { b'b' => rng.int(4, 6), b's' => rng.int(5, 7), _ => 8 };
        for (k, (x, y)) in places.into_iter().enumerate() { beds[y][x] = if k < full as usize { crop } else { b'=' }; }
    }
    let mut poles: Vec<_> = (1..end).filter(|x| *x != gate).collect();
    rng.shuffle(&mut poles);
    for (i, x) in poles.into_iter().enumerate() { beds[1][x] = if i < 4 { b't' } else if i < 7 { b'c' } else { b'=' }; }
    beds.into_iter().enumerate().flat_map(move |(y, row)| row.into_iter().enumerate().map(move |(x, c)| (a + x as i32, b + y as i32, c, Spot::Village)))
}
/// Whether what stands there is a garden's wall, which is of stone wherever it is.
pub(crate) fn walled(x: i32, y: i32) -> bool { let (a, b) = (x - KITCHEN_AT.0, y - KITCHEN_AT.1); (0..13).contains(&a) && (0..9).contains(&b) }

/// How far inside the meadow, 0 at its edge and 1 in its middle.
fn within_meadow(seed: u32, x: i32, y: i32) -> f32 {
    let (dx, dy) = ((x as f32 + 0.5 - MEADOW.0) / MEADOW.2, (y as f32 + 0.5 - MEADOW.1) / MEADOW.3);
    1. - dx.hypotenuse(dy) + (lumps(seed ^ 0x3d1, x, y, 4.) - 0.5) * 0.5
}
/// Where no tree is wanted: on the meadow, so that it stays one (one or two at its edge may be), and before the gate, where people go.
pub(crate) fn clear(seed: u32, x: i32, y: i32) -> bool { within_meadow(seed, x, y) > 0.12 || (x as f32 + 0.5 - GATE.0).hypotenuse(y as f32 + 0.5 - GATE.1) < 4. }
/// Which flowers stand here, if any do: one kind to a drift, and drifts lie along the hill with plain grass between them. 0 to 1
/// is how thick they are.
fn drift(seed: u32, x: i32, y: i32) -> Option<(u8, f32)> {
    let edge = within_meadow(seed, x, y);
    if edge <= 0. { return None; }
    // Long lumps, a little aslant.
    let (a, b) = (y + x / 2, x * 2 - y / 2);
    let mut best = (0, 0.);
    for k in 0..DRIFTS { let v = lumps(seed ^ 0x2cd4 ^ k as u32, a, b, 6.); if v > best.1 { best = (k, v); } }
    let thick = ((best.1 - 0.5) * 4.).smaller(edge * 3.).clamp(0., 1.);
    (thick > 0.1).then_some((best.0, thick))
}

/// How many grains of a whole figure hang on nothing: for whoever draws a new one.
pub fn adrift(f: gem_matter::Figure) -> usize { let mut out = vec![]; crate::ether::Body::of(f, true, 0).loose(crate::ether::lean(f), &mut Default::default(), &mut out); out.len() }

impl Floor {
    /// Whether it is the land itself, and no other open place: those have no gardens.
    fn has_gardens(&self) -> bool { self.w == W && self.h == H && self.is_land() }
    /// See `drift`.
    pub fn drift(&self, x: i32, y: i32) -> Option<(u8, f32)> { if self.has_gardens() { drift(self.seed, x, y) } else { None } }
    /// Walls, paths and beds, before the ground settles.
    pub(crate) fn lay_gardens(&mut self) {
        let mut rng = dice_for(self.seed, "garden");
        let arch_rise = ARCH_H + dice_for(self.seed, "garden arch").int(0, 2) as f32 * 0.125;
        let roof = self.ground[self.idx(GATE.0, GATE.1)] + arch_rise;
        let crown = roof + 0.5;
        for (x, y, c, spot) in tiles(self.seed) {
            let i = (y * self.w + x) as usize;
            // Whoever built it took away what rock there was.
            if self.tiles[i] == Tile::Wall && self.soil[i] == Soil::Rock { (self.tiles[i], self.flags[i], self.ceil[i], self.room_at[i]) = (Tile::Floor, 0, SKY, spot as i16); }
            if !self.tiles[i].open() || self.ceil[i] < SKY { continue; }
            let g = self.ground[i];
            match c {
                // A course is gone here and there.
                b'#' | b'x' => { let top = (g + WALL_H - if c == b'x' { 0.5 } else if rng.chance(0.2) { 0.25 } else { 0. }).smaller(HIGHEST); self.wall(x, y, g - 0.5, top, crate::map::Biome::Stone); }
                b'P' => self.wall(x, y, g - 0.5, crown, crate::map::Biome::Stone),
                b'A' => { self.plot(x, y, Spot::GardenGate, g, roof); self.over[i] = crown; }
                b'.' | b'w' => self.soil[i] = Soil::Path,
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
        let mut rng = dice_for(self.seed, "beds");
        for (x, y, c, _) in tiles(self.seed) {
            let Some((kind, face)) = planted(c) else { continue };
            if kind == ThingKind::Well && !WELL_DUG { continue; }
            let i = (y * self.w + x) as usize;
            if self.tiles[i] != Tile::Floor || self.flags[i] & SOLID != 0 { continue; }
            let room = self.room_at[i].max(0) as usize;
            for (n, (a, b)) in stands(kind).iter().enumerate() {
                let turn = match kind { ThingKind::Trellis | ThingKind::Well | ThingKind::Wicket => 0., ThingKind::Sunflower => 0.6 * (rng.unit() - 0.5), _ => rng.unit() * std::f32::consts::TAU };
                let t = self.add_thing(kind, x as f32 + 0.5 + a, y as f32 + 0.5 + b, room);
                (t.face, t.v) = (face + turn, (kind == ThingKind::Sunflower && n != 1) as u8);
            }
        }
    }
    /// Where a garden's wall will not last.
    pub(crate) fn garden_cracked(&self) -> impl Iterator<Item = Weak> + '_ {
        tiles(self.seed).filter(|t| t.2 == b'x' && self.has_gardens()).map(|(x, y, _, _)| { let i = (y * self.w + x) as usize; Weak { x, y, room: self.room_at[i - 1], ground: self.ground[i - 1], left: WALL_STANDS } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    /// Three sunflowers to a tile: whichever is cut goes, tall or not, and the other two stay as they were.
    #[test]
    fn each_plant_is_cut_by_itself() {
        for low in [0, 1] {
            let mut w = World::lab_land(7);
            let all: Vec<usize> = (0..w.floor.things.len()).filter(|i| w.floor.things[*i].kind == ThingKind::Sunflower).collect();
            let i = *all.iter().find(|i| w.floor.things[**i].v == low).unwrap();
            let by: Vec<usize> = all.iter().copied().filter(|k| *k != i && (w.floor.things[*k].x.floor(), w.floor.things[*k].y.floor()) == (w.floor.things[i].x.floor(), w.floor.things[i].y.floor())).collect();
            assert_eq!(by.len(), 2);
            for _ in 0..200 { if w.floor.things[i].gone { break; } let t = &w.floor.things[i]; let eye = gem_matter::V(t.x, t.y, 0.6); w.chip(i, 3, 0.4, crate::ether::Cut::Blade { eye, normal: gem_matter::V(0., 0., 1.) }); }
            assert!(w.floor.things[i].gone, "it stands");
            assert!(by.iter().all(|k| !w.floor.things[*k].gone && w.prop(*k).is_none()), "its neighbours felt it");
        }
    }
}
