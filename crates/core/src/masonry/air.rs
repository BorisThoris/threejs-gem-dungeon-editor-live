//! Open grain paths between faces of a kept wall.

use gem_matter::same::Alike;
use super::{TILE, Wall, Walls};

pub(crate) type Ports = [(i32, i32); 4];
pub(crate) type Vents = [[u16; 4]; 4];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Port {
    pub side: usize,
    pub span: (i32, i32),
    pub band: (i32, i32),
}
impl Walls {
    /// How many grains of opening connect each pair of faces, within the air alongside them.
    pub(crate) fn vents(&self, w: &Wall, ports: Ports) -> Vents {
        self.passages(w, std::array::from_fn(|side| Port { side, span: (0, TILE), band: ports[side] }))
    }

    /// The connections between parts of the faces, within the height the material can reach.
    pub(crate) fn passages<const N: usize>(&self, w: &Wall, ports: [Port; N]) -> [[u16; N]; N] {
        let mut ways = [[0u16; N]; N];
        let mut open = ports.iter().map(|p| p.band).filter(|(lo, hi)| lo < hi);
        let (Some(a), Some(b)) = (open.next(), open.next()) else { return ways };
        let span = |(bottom, top): (i32, i32), (lo, hi): (i32, i32)| (bottom.smaller(lo), top.larger(hi));
        let (bottom, top) = open.fold(span(a, b), span);
        let (x, y) = (w.x * TILE, w.y * TILE);
        let width = TILE as usize;
        let layer = width * width;
        let mut filled = vec![false; (top - bottom) as usize * layer];
        let index = |gx, gy, gz| ((gz - bottom) * TILE * TILE + (gy - y) * TILE + gx - x) as usize;
        for b in self.left(w) {
            let [ax, ay, az] = b.from.map(i32::from);
            let [bx, by, bz] = b.to.map(i32::from);
            let (left, right) = (ax.larger(x), bx.smaller(x + TILE));
            if right <= left { continue; }
            for z in az.larger(bottom)..bz.smaller(top) { for y in ay.larger(y)..by.smaller(y + TILE) {
                let first = index(left, y, z);
                filled[first..first + (right - left) as usize].fill(true);
            } }
        }
        for &[gx, gy, gz] in self.removed_at(w.x, w.y) {
            if (bottom..top).contains(&gz) { filled[index(gx, gy, gz)] = false; }
        }
        let mut queue = Vec::new();
        for Port { side, span, band } in ports { for z in band.0..band.1 { for along in span.0 as usize..span.1 as usize {
            // Search only from faces that open onto air, so a cavity in the stone can stay asleep.
            let start = (z - bottom) as usize * layer + match side {
                0 => along * width + width - 1, 1 => (width - 1) * width + along, 2 => along * width, _ => along,
            };
            if std::mem::replace(&mut filled[start], true) { continue; }
            queue.clear();
            queue.push(start);
            let mut mouth = [0u16; N];
            let mut head = 0;
            while let Some(&i) = queue.get(head) {
                head += 1;
                let (x, y, z) = (i % width, i / width % width, bottom + (i / layer) as i32);
                let ends = [x == width - 1, y == width - 1, x == 0, y == 0];
                if ends.into_iter().any(|e| e) {
                    for (n, p) in ports.iter().enumerate() {
                        let along = if p.side % 2 == 0 { y } else { x } as i32;
                        if ends[p.side] && (p.span.0..p.span.1).contains(&along) && (p.band.0..p.band.1).contains(&z) {
                            mouth[n] = mouth[n].saturating_add(1);
                        }
                    }
                }
                let mut visit = |j| { if !std::mem::replace(&mut filled[j], true) { queue.push(j); } };
                if x > 0 { visit(i - 1); }
                if x + 1 < width { visit(i + 1); }
                if y > 0 { visit(i - width); }
                if y + 1 < width { visit(i + width); }
                if z > bottom { visit(i - layer); }
                if z + 1 < top { visit(i + layer); }
            }
            for a in 0..N { for b in a + 1..N {
                ways[a][b] = ways[a][b].saturating_add(mouth[a].smaller(mouth[b]));
                ways[b][a] = ways[a][b];
            } }
        } } }
        ways
    }
}

#[test]
fn smoke_passes_a_bent_cut_and_stops_at_the_plug() {
    use crate::{World, map::Biome};
    use gem_matter::Stuff;
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (x, y) = (7, 8);
    w.wall_laid(x, y);
    let at = (y * w.floor.w + x) as u32;
    let (left, row, high) = (x * TILE, y * TILE + TILE / 3, TILE + TILE / 2);
    let elbow = left + TILE / 2;
    let mut cuts: Vec<_> = (left..elbow).map(|gx| [gx, row, high]).chain((elbow..left + TILE).map(|gx| [gx, row + 2, high])).collect();
    w.floor.walls.removed.insert(at, cuts.clone());
    let mut open = w.clone();
    cuts.extend([[elbow - 1, row + 1, high], [elbow - 1, row + 2, high]]);
    cuts.sort_unstable();
    open.floor.walls.removed.insert(at, cuts);
    let mut restored = World::save_unpack(&open.save_pack()).0.expect("the bent cut saves");
    let start = (6.5, 8.5);
    let across = (8.5, 8.5);
    let run = |w: &mut World| {
        w.lab_gas(Stuff::Ash, start.0, start.1, 0.9, 0.9);
        for _ in 0..crate::tuning::senses::SMOKE_EVERY { w.step(&crate::Input::default()); }
        w.audit().unwrap();
        assert_eq!(w.air_of(Stuff::Ash, 7.5, 8.5), 0., "the wall does not store a roomful of air");
        w.air_of(Stuff::Ash, across.0, across.1)
    };
    assert_eq!(run(&mut w), 0., "two blind recesses do not join");
    let leaked = run(&mut open);
    assert!(leaked > 0. && leaked < crate::tuning::gas::LEAST, "only a trace gets round the bent cut, got {leaked}");
    assert_eq!(run(&mut restored), leaked, "reload rebuilds the same connections");
}

#[test]
fn a_pool_seeps_through_a_low_cut_and_stops_at_a_high_one() {
    use crate::{World, map::Biome, flow::Why};
    use gem_matter::Stuff;
    let mut w = World::lab_walls(5, Biome::Stone, 1);
    let (x, y) = (7, 8);
    w.wall_laid(x, y);
    let tile = (y * w.floor.w + x) as u32;
    let (left, row) = (x * TILE, y * TILE + TILE / 3);
    let elbow = left + TILE / 2;
    let cut = |w: &mut World, z, joined| {
        let mut cuts: Vec<_> = (left..elbow).map(|gx| [gx, row, z])
            .chain((elbow..left + TILE).map(|gx| [gx, row + TILE / 4, z])).collect();
        if joined { cuts.extend((row + 1..=row + TILE / 4).map(|gy| [elbow - 1, gy, z])); }
        cuts.sort_unstable();
        w.floor.walls.removed.insert(tile, cuts);
    };
    let mut high = w.clone();
    let mut blind = w.clone();
    cut(&mut high, 1, true);
    let mut above = high.clone();
    cut(&mut blind, 0, false);
    cut(&mut w, 0, true);
    for (w, depth, passes) in [(&mut high, 0.24, false), (&mut above, 0.34, true), (&mut blind, 0.34, false), (&mut w, 0.34, true)] {
        let source = (6.875, 8.375);
        w.pour(Stuff::Water, source.0, source.1, depth);
        let mut restored = World::save_unpack(&w.save_pack()).0.expect("the pool and cut save together");
        let cross = |w: &mut World| {
            for _ in 0..crate::tuning::flow::EVERY * 4 { w.step(&crate::Input::default()); }
            w.audit().unwrap();
            assert_eq!(w.pools.gone(Stuff::Water, Why::Lost), 0.);
            assert_eq!(w.pools.on(x, y, |s| s == Stuff::Water), 0.);
            w.pools.at(8.125, 8.625).map_or(0., |p| p.1)
        };
        let got = cross(w);
        assert_eq!(got > 0., passes, "lower connected cut {passes}, {got} crossed");
        assert_eq!(cross(&mut restored), got);
    }
}
