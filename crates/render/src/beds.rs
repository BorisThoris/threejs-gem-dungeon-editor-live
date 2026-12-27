//! The ground over a room whose roof is gone, as one sees it from below (`gem_core::beds`): the underside of the lowest bed, the
//! layers it lies in where one looks at the edge of a hole, the lumps on their way down, and what runs out. What of it lies on
//! the floor is one with the other heaps, in `heaps`. `dug.wgsl` paints all of it by the colour and the kind that stand in `ends`.

use crate::level::{CEILING, FLOOR, GROUND, Slab, WALL};
use crate::masonry::RAW;
use gem_core::beds::{Ground, TILE};
use gem_core::map::Floor;
use gem_core::places::Which;
use gem_core::tuning::beds::ROOF;

/// The sky, as `dug.wgsl` counts it among the kinds, and its colour.
const SKY: u8 = 7;
const DAY: [u8; 3] = [150, 178, 204];
/// Wet sand is darker, by so many of 256.
const WET: u32 = 190;

/// The material group of a piece of ground. The sky has a separate code.
fn lies(of: Ground) -> u8 {
    use Ground::*;
    match of { Slate | Coal => 1, Gravel | Flint => 3, _ => 0 }
}
/// Its colour: the bank's, where it has that stuff, and so the same as in the heap it makes.
fn ink(of: Ground) -> [u8; 3] {
    let heaps = || of.row().heaps.rgb().unwrap_or(of.row().rgb);
    match of { Ground::Earth | Ground::Sand | Ground::Gravel | Ground::Clay => heaps(), Ground::Drowned => heaps().map(|v| (v as u32 * WET / 256) as u8), _ => of.row().stuff.rgb().unwrap_or(of.row().rgb) }
}
/// Gives a slab the colour and the look of a kind of ground.
pub(crate) fn dress(s: &mut Slab, of: Ground) { let [r, g, b] = ink(of); (s.meta[3], s.ends) = (GROUND, [r, g, b, lies(of)]); }
fn up(z: i32) -> f32 { z as f32 / TILE as f32 }

#[derive(Default)]
pub struct Beds { pub slabs: Vec<Slab>, /// What lies loose on the floor, which goes to the card with it, and all of that together.
    loose: Vec<Slab>, all: Vec<Slab>, key: (Option<Which>, u32, usize), moved: bool }
impl Beds {
    /// Whether they are other slabs than before.
    pub fn follow(&mut self, f: &Floor, biomes: &[u8]) -> bool {
        let (b, key) = (&f.beds, (Some(f.which()), f.beds.rev, f.opened.len()));
        let moves = !b.lumps.is_empty();
        if key == self.key && !moves && !self.moved { return false; }
        (self.key, self.moved) = (key, moves);
        self.slabs.clear();
        for p in &b.pieces {
            let (x, y) = b.at(p.col);
            let (over, i) = (b.over(x, y), f.idx(x as f32 + 0.5, y as f32 + 0.5));
            let low = over.first().map_or(b.top(x, y).unwrap_or(0), |o| o.lo);
            let mut s = Slab { pos: [x as f32, y as f32, up(low), 0.], size: [1., 1.], meta: [CEILING, 0, 0, GROUND], ends: [DAY[0], DAY[1], DAY[2], SKY], ..Default::default() };
            // Under another place's floor, or a cave: that is stone, and nothing of it is loose.
            if !b.sky(x, y) { dress(&mut s, Ground::Granite); }
            if let Some(o) = over.first() { dress(&mut s, o.of); }
            if !f.roof_hole(i) { self.slabs.push(s); }
            for (k, (dx, dy)) in [(-1, 0), (0, -1), (1, 0), (0, 1)].into_iter().enumerate() {
                let (a, c) = (x + dx, y + dy);
                let mut face = |from: i32, to: i32, of: Option<Ground>| {
                    let to = to.min(low);
                    if to <= from { return; }
                    let mut s = Slab { pos: [x as f32 + (dx > 0) as u8 as f32, y as f32 + (dy > 0) as u8 as f32, up(from), 0.], size: [1., up(to - from)], meta: [WALL + k as u8, biomes.get(i).copied().unwrap_or(0), 0, RAW], ..Default::default() };
                    if let Some(of) = of { dress(&mut s, of); }
                    self.slabs.push(s);
                };
                // The edge of the roof that is still there, and the layers over it.
                if !b.open(a, c) && let Some(z) = b.built(x, y) { face(z, z + ROOF, None); }
                for o in b.over(a, c) { face(o.lo, o.hi, Some(o.of)); }
            }
        }
        for l in &b.lumps {
            let (x, y) = b.at(l.col);
            let (x, y, z) = (x as f32 + (l.part & 1) as f32 * 0.5, y as f32 + (l.part >> 1) as f32 * 0.5, l.z as f32 / (TILE * TILE) as f32);
            self.lump([x, y, z], [0.5, up(l.thick)], l.of);
        }
        true
    }
    /// All that goes to the card, if any of it is another than before: `loose` is what lies on the floor now, if that has changed.
    pub fn with(&mut self, loose: Option<Vec<Slab>>, moved: bool) -> Option<&mut [Slab]> {
        if loose.is_none() && !moved { return None; }
        if let Some(l) = loose { self.loose = l; }
        self.all.clear();
        self.all.extend(self.loose.iter().chain(&self.slabs));
        Some(&mut self.all)
    }
    /// The same quarter-tile block the rules move. Loose pours travel as the grains emitted by the simulation.
    fn lump(&mut self, [x, y, z]: [f32; 3], [wide, high]: [f32; 2], of: Ground) {
        let mut put = |pos: [f32; 4], size: [f32; 2], kind: u8| { let mut s = Slab { pos, size, meta: [kind, 0, 0, 0], ..Default::default() }; dress(&mut s, of); self.slabs.push(s); };
        put([x, y, z, 0.], [wide; 2], CEILING);
        put([x, y, z + high, z], [wide; 2], FLOOR);
        // Seen from outside: the face that looks east is on the east side.
        put([x + wide, y, z, z], [wide, high], WALL);
        put([x, y + wide, z, z], [wide, high], WALL + 1);
        put([x, y, z, z], [wide, high], WALL + 2);
        put([x, y, z, z], [wide, high], WALL + 3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::World;

    #[test]
    fn a_shaft_has_no_ceiling_card_over_the_lower_mouth() {
        let mut w = World::lab_two(5);
        let hole = w.links().holes[0];
        let (x, y) = w.links().lie(hole.under).under(hole.x, hole.y);
        w.place_within(hole.under, |w| {
            let mut b = Beds::default();
            let above = (x, y - 1);
            w.floor.ground_over((x, above.1, x + 1, y + 1), &[(Ground::Slate, TILE)], None);
            w.lab_unroof(x, above.1, x + 1, y + 1);
            assert!(w.floor.roof_hole(w.floor.idx(x as f32 + 0.5, y as f32 + 0.5)));
            assert!(w.floor.beds.open(x, y) && w.floor.beds.open(above.0, above.1));
            assert!(b.follow(&w.floor, &[]));
            let ceilings = b.slabs.iter().filter(|s| s.meta[0] == CEILING).map(|s| (s.pos[0] as i32, s.pos[1] as i32)).collect::<Vec<_>>();
            assert_eq!(ceilings, vec![above]);
        }).expect("the room below is awake");
    }

    #[test]
    fn the_edge_of_a_hole_shows_the_layers_over_the_room() {
        let mut w = World::lab_beds(5, &[(Ground::Slate, 64), (Ground::Clay, 64), (Ground::Granite, 256)], None);
        let mut b = Beds::default();
        b.follow(&w.floor, &[]);
        assert!(b.slabs.is_empty(), "nobody has opened it");
        w.lab_unroof(8, 5, 11, 8);
        for z in w.floor.beds.pieces.iter().map(|p| p.col).collect::<Vec<_>>() { assert!(w.floor.beds.over(w.floor.beds.at(z).0, w.floor.beds.at(z).1).len() == 3); }
        assert!(b.follow(&w.floor, &[]));
        // Nine tiles of slate from below, and twelve edges of the roof round them.
        let of = |k: u8, mark: u8| b.slabs.iter().filter(|s| if k == CEILING { s.meta[0] == CEILING } else { s.meta[0] >= WALL } && s.meta[3] == mark).count();
        assert_eq!((of(CEILING, GROUND), of(WALL, RAW)), (9, 12));
        for s in b.slabs.iter().filter(|s| s.meta[0] == CEILING) {
            let (x, y) = (s.pos[0] as i32, s.pos[1] as i32);
            assert_eq!(s.pos[2], up(w.floor.beds.over(x, y)[0].lo));
        }
        assert!(!b.follow(&w.floor, &[]) , "nothing has changed");
        assert!(b.slabs.iter().filter(|s| s.meta[3] == GROUND).all(|s| s.program() == crate::level::Program::Dug));
    }
}
