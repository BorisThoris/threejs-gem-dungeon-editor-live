//! The holes left in courtyard stonework before the delver arrives.

use gem_matter::same::Alike;
use super::*;

impl Floor {
    /// Wear a few exposed faces while keeping the foot, cap and contacts of each stone whole.
    pub(crate) fn weather_masonry(&mut self) {
        use crate::tuning::bond::MEGALITHIC;
        // Long courses reach beyond the tile that owns a stone.
        let exit = |x: i32, y: i32| crate::land::CRACKED.iter().any(|&(a, b)| (a - x).abs() <= WEATHER_EXIT && (b - y).abs() <= WEATHER_EXIT);
        let patches = {
            let f = &*self;
            let mut yard = Yard::new(f);
            let mut faces = Vec::new();
            for (i, p) in f.walls.plots.iter().enumerate() {
                if p.is != Is::Wall || p.way != MEGALITHIC { continue; }
                let (x, y) = (i as i32 % f.w, i as i32 / f.w);
                if exit(x, y) { continue; }
                for (side, (dx, dy)) in SIDES.into_iter().enumerate() {
                    let (a, b) = (x + dx, y + dy);
                    if !f.inside(a, b) { continue; }
                    let front = (b * f.w + a) as usize;
                    if f.tiles[front] != Tile::Floor || f.door_at[front] >= 0
                        || f.things.iter().any(|t| !t.gone && is_hung(t.kind) && (t.x - a as f32 - 0.5).abs() < 1. && (t.y - b as f32 - 0.5).abs() < 1.) { continue; }
                    let rank = crate::paving::hash(x, y, side as i32, f.seed ^ WEATHER_SALT);
                    faces.push((rank, x, y, side, front));
                }
            }
            faces.sort_unstable();
            let mut patches: Vec<((i32, i32), Vec<[i32; 3]>)> = vec![];
            for (rank, x, y, side, front) in faces {
                if patches.iter().any(|&((a, b), _)| (a - x).abs() + (b - y).abs() < WEATHER_APART) { continue; }
                let (k, on) = axis(side);
                let along = 1 - k;
                let tile = [x * TILE, y * TILE];
                let face = tile[k] + i32::from(on) * TILE;
                let view = (f.ground[front] / GRAIN).round() as i32;
                let stones = yard.reach(x, y);
                if stones.iter().any(|s| exit(s.x, s.y) || s.tiles().any(|(a, b)| exit(a, b))) { continue; }
                let stone = stones.iter().filter_map(|s| {
                    let edge = if on { s.to[k] } else { s.from[k] };
                    if edge != face || bond::is_cap(s.key) || s.to[k] - s.from[k] <= WEATHER_DEPTH * 2 { return None; }
                    let low = (s.from[along] + 1).larger(tile[along] + 1);
                    let high = (s.to[along] - 1).smaller(tile[along] + TILE - 1);
                    let foot = (s.from[2] + 1).larger(view + WEATHER_FOOT);
                    let top = s.to[2] - 1;
                    if high - low < WEATHER_WIDE || top - foot < WEATHER_HIGH { return None; }
                    Some((crate::paving::hash(s.x, s.y, s.key as i32, rank), low, high, foot, top))
                }).min();
                let Some((_, lo, hi, foot, top)) = stone else { continue; };
                let (u, h) = ((lo + hi) / 2, (foot + top) / 2);
                let (wide, high) = (((hi - lo) / 2).smaller(WEATHER_WIDE), ((top - foot) / 2).smaller(WEATHER_HIGH));
                let depth = WEATHER_DEPTH - (rank % 2) as i32;
                let mut cuts = vec![];
                for z in foot..top { for t in lo..hi { for d in 0..depth {
                    let (a, b) = (t - u, z - h);
                    let rough = (crate::paving::hash(t, z, 0, rank) % 4) as i32;
                    if 5 * (a * a * high * high + b * b * wide * wide) > (5 - d + rough - 1) * wide * wide * high * high { continue; }
                    let mut g = [0, 0, z];
                    g[along] = t;
                    g[k] = if on { face - 1 - d } else { face + d };
                    cuts.push(g);
                } } }
                cuts.sort_unstable();
                patches.push(((x, y), cuts));
                if patches.len() == WEATHER_SITES { break; }
            }
            patches
        };
        if patches.is_empty() { return; }
        self.walls.wide = self.w;
        let mut tiles = Vec::new();
        for ((x, y), cuts) in patches {
            self.walls.removed.insert((y * self.w + x) as u32, cuts);
            tiles.push((x, y));
        }
        let walls = {
            let mut yard = Yard::new(self);
            let mut owners: Vec<_> = tiles.iter().flat_map(|&(x, y)| yard.reach(x, y).iter().map(|s| (s.x, s.y)).collect::<Vec<_>>()).collect();
            owners.extend(tiles);
            owners.sort_unstable();
            owners.dedup();
            owners.into_iter().map(|(x, y)| {
                let mut w = fresh(self, &mut yard, x, y);
                w.busy = false;
                w
            }).collect::<Vec<_>>()
        };
        for w in walls { self.walls.keeps(w, self.w, self.tiles.len()); }
    }
}

#[cfg(test)]
#[test]
fn the_generated_wall_has_a_recess_that_stops_at_stone() {
    let w = World::above(crate::land::LAND, crate::Delver::ALL[0]);
    let again = Floor::land(crate::land::LAND);
    let dent = w.floor.walls.removed_grains().copied().collect::<Vec<_>>();
    assert_eq!(dent, again.walls.removed_grains().copied().collect::<Vec<_>>(), "the seed keeps the same worn faces");
    let (at, (dx, dy), face) = dent.iter().find_map(|g| {
        let (x, y) = (g[0].div_euclid(TILE), g[1].div_euclid(TILE));
        let p = g.map(|n| (n as f32 + 0.5) * GRAIN);
        SIDES.into_iter().find_map(|(dx, dy)| {
            let outer = if dx == -1 { g[0].rem_euclid(TILE) == 0 } else if dx == 1 { g[0].rem_euclid(TILE) == TILE - 1 }
                else if dy == -1 { g[1].rem_euclid(TILE) == 0 } else { g[1].rem_euclid(TILE) == TILE - 1 };
            if !outer || w.floor.tiles[((y + dy) * w.floor.w + x + dx) as usize] != Tile::Floor { return None; }
            let a = [p[0] + dx as f32 * 0.5, p[1] + dy as f32 * 0.5, p[2]];
            let hit = crate::nav::shot(&w.floor, (a[0], a[1], a[2]), (-dx as f32, -dy as f32, 0.), 1.).line();
            (hit > 0.5 && hit < 0.75).then_some((p, (dx, dy), hit))
        })
    }).expect("a worn face admits a ray into the recess but stops it inside the wall");
    let saved = World::resume(&w.save_exact()).expect("the generated wear can be saved");
    let roof = w.floor.ceil[w.floor.idx(at[0], at[1])];
    for world in [&w, &saved] {
        let f = &world.floor;
        let i = f.idx(at[0], at[1]);
        assert_eq!(f.tiles[i], Tile::Wall);
        assert_eq!(f.ceil[i], roof);
        assert!(f.stands_at(at).is_none());
        let [x, y, z] = [at[0] + dx as f32 * 0.5, at[1] + dy as f32 * 0.5, at[2]];
        let ray = crate::nav::shot(f, (x, y, z), (-dx as f32, -dy as f32, 0.), 1.);
        assert_eq!(ray.line(), face);
        let point = [x - dx as f32 * (face + GRAIN / 4.), y - dy as f32 * (face + GRAIN / 4.), z];
        assert!(f.stands_at(point).is_some(), "the material behind the recess stays");
    }
    println!("seed {} worn face {:?} from {dx},{dy}, contact {face}, approach height {}", w.floor.seed, at, w.floor.ground_at(at[0] + dx as f32 * 2.4, at[1] + dy as f32 * 2.4));
}
