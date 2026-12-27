//! Floors and roofs that are of many small things of one sort, off the shelf (`blocks` in matter): cobbles with moss and earth between them, tiles,
//! bricks over the flues, chips of bone and slate. Where each lies is told here, and `paving` does the rest, as with flags and boards.

use gem_matter::same::Alike;
use crate::map::Biome;
use crate::paving::{Bed, Cut, GAP, Grain, Lay, Still, TILE, hash, within};
use crate::tuning::paving::{Course, DAMP, DARK, DROPS, FLUES, GRATE, GRATED, HIGH, LOW, COURSE_MOSS, RIVET, SEEPS, THICK, VENTS};
use gem_matter::Stuff;
use gem_matter::blocks::{One, PART, Sort};

/// How a look lays its floors, if it does so in courses.
pub(crate) fn course(look: Biome) -> Option<&'static Course> {
    use crate::tuning::paving::{BRICKS, CHIPS, COBBLES, TILES};
    match look { Biome::Moss => Some(&COBBLES), Biome::Cistern => Some(&TILES), Biome::Ember => Some(&BRICKS), Biome::Bone => Some(&CHIPS), Biome::Timber | Biome::Stone => None }
}
/// What the slabs of its roofs are of, and what bears them where that is not wood.
pub(crate) fn roofed(look: Biome) -> (Stuff, Stuff) {
    match look { Biome::Timber => (Stuff::Wood, Stuff::Wood), Biome::Cistern => (Stuff::Brick, Stuff::Stone), Biome::Ember => (Stuff::Iron, Stuff::Iron), Biome::Bone => (Stuff::Stone, Stuff::Bone), Biome::Stone | Biome::Moss => (Stuff::Stone, Stuff::Stone) }
}
/// Whether nobody there would hang a roof on wood: it drowns, it burns, or there was something at hand that is longer dead.
pub(crate) fn no_wood(look: Biome) -> bool { matches!(look, Biome::Cistern | Biome::Ember | Biome::Bone) }

/// What a thing in a course is of. White tiles make a figure among the others, and every other chip or so is of bone.
fn of(look: Biome, sort: Sort, at: [i32; 2], own: u32) -> Stuff {
    match look {
        Biome::Cistern => { let far = [0, 1].map(|k| (at[k].div_euclid(TILE / 2).rem_euclid(8) * 2 - 7).abs()); if far[0] + far[1] == 8 { Stuff::Stone } else { Stuff::Brick } }
        Biome::Bone => if within(hash(own as i32, 31, 0, 95), 100) < 46 { Stuff::Bone } else { Stuff::Stone },
        _ => sort.row().of,
    }
}

impl Lay<'_> {
    /// Whether a grate is let into the floor there rather than what else it is laid with: over a drain, or over the flues. One in so many tiles each way,
    /// with floor on all four sides of it. `flat`: how high a tile is, if one of this room's.
    pub(crate) fn grated(&self, t: [i32; 2], flat: impl Fn([i32; 2]) -> Option<i32>) -> bool {
        if !matches!(self.look, Biome::Cistern | Biome::Ember) { return false; }
        let every = if self.look == Biome::Ember { FLUES } else { GRATED };
        let part = t.map(|k| k.div_euclid(every));
        let die = |k: i32| within(hash(part[0], part[1], k, self.salt ^ 0x57), every);
        if t.map(|k| k.rem_euclid(every)) != [die(0), die(1)] { return false; }
        let Some(own) = flat(t) else { return false };
        [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().all(|(x, y)| flat([t[0] + x, t[1] + y]) == Some(own))
    }
    pub(crate) fn coursed(&self, t: [i32; 2], c: &Course) -> Vec<Bed> {
        let lay = |cut, of, thick, sort, gone| { let mut b = self.bed(cut, |whim| [0, 0, 0, 1, -1][within(whim, 5) as usize], thick, of, Cut::Flat); (b.sort, b.still) = (sort, if gone { Still::Gone } else { Still::Whole }); b };
        if self.grate(t) { return vec![lay((t.map(|k| k * TILE), t.map(|k| (k + 1) * TILE)), Stuff::Iron, THICK.0, None, false)]; }
        let lift = t[1].div_euclid(2);
        let (mut all, mut v) = (vec![], lift * TILE * 2);
        for (i, broad) in c.rows.iter().enumerate() {
            if v + broad > t[1] * TILE && v < (t[1] + 1) * TILE {
                let row = lift * c.rows.len() as i32 + i as i32;
                let edge = |k: i32| (v.div_euclid(TILE)..=(v + broad - 1).div_euclid(TILE)).any(|y| self.level([k - 1, y]) != self.level([k, y]));
                // What would leave a sliver by a wall or a kerb ends there.
                let joint = |k: i32| {
                    let at = k * c.pitch + c.shift * row.rem_euclid(2) + within(hash(k, row, 0, self.salt ^ 0x56), 2 * c.stray + 1) - c.stray;
                    let e = (at + TILE / 2).div_euclid(TILE);
                    if (at - e * TILE).abs() * 2 < c.pitch && edge(e) { e * TILE } else { at }
                };
                let mut ends: Vec<i32> = ((t[0] * TILE).div_euclid(c.pitch) - 3..=((t[0] + 1) * TILE).div_euclid(c.pitch) + 3).map(joint).collect();
                ends.dedup();
                for e in ends.windows(2).filter(|e| e[1] > t[0] * TILE && e[0] < (t[0] + 1) * TILE) {
                    let Some(cut) = self.cut([e[0], v], [e[1], v + broad], t) else { continue };
                    let own = hash(cut.0[0], cut.0[1], 1, self.salt);
                    all.push(lay(cut, of(self.look, c.sort, cut.0, own), c.sort.row().size[2] / PART, Some(c.sort), within(own, 1000) < c.gone));
                }
            }
            v += broad;
        }
        all
    }
}

/// What lies between them, and where one is gone: what they were bedded in, and what has come up through it since.
fn between(look: Biome, b: &Bed, u: i32, v: i32, high: i32) -> Grain {
    let fleck = within(hash(u, v, 0, 98), 3);
    let (of, up) = match look {
        // Moss is where it is damp, in patches wider than a tile, and stands higher than the earth it grows on.
        Biome::Moss => if damp(u, v) > COURSE_MOSS { (Stuff::Creeper, 3 + fleck) } else { (Stuff::Earth, 0) },
        Biome::Cistern | Biome::Bone => (Stuff::Lime, 0),
        Biome::Ember => (Stuff::Ash, 0),
        _ => (Stuff::Earth, 0),
    };
    Grain { high: (high + up).smaller(HIGH) as i8, tone: (fleck - if of == Stuff::Earth { DAMP } else { 3 }) as i8, of: Some((b.id, of)) }
}
/// How damp the ground is, of a hundred: evenly from one place to the next, and on for good.
fn damp(u: i32, v: i32) -> i32 {
    let at = |every: i32, salt: u32| {
        let ([a, b], [x, y]) = ([u, v].map(|k| k.div_euclid(every)), [u, v].map(|k| k.rem_euclid(every)));
        let h = |i: i32, j: i32| within(hash(a + i, b + j, 0, salt), 101);
        ((h(0, 0) * (every - x) + h(1, 0) * x) * (every - y) + (h(0, 1) * (every - x) + h(1, 1) * x) * y) / (every * every)
    };
    (at(34, 0x71) * 2 + at(9, 0x72)) / 3
}
/// A grain of one of them.
pub(crate) fn small(look: Biome, b: &Bed, one: &One, u: i32, v: i32) -> Grain {
    if b.still == Still::Gone { return between(look, b, u, v, -LOW); }
    let (x, y) = (u - b.from[0], v - b.from[1]);
    let (x, y) = if b.along == 1 { (y, x) } else { (x, y) };
    let high = |top: i32| b.up + top - one.size[2];
    if matches!(b.still, Still::Loose | Still::Broken) {
        // Nothing holds them but each other: there is only the dark between them, and when they go, some went before and the rest are cracked across.
        let die = |k: i32, n: i32| within(hash(b.id as i32, k, 0, 90), n);
        let (long, broken) = (b.to[b.along as usize] - b.from[b.along as usize], b.still == Still::Broken);
        let there = one.column(x, y).filter(|_| x > 0 && x < long - 1 && !(broken && (die(1, 4) == 0 || x == long / 2 + within(hash(b.id as i32, y.div_euclid(2), 1, 92), 3) - 1)));
        let Some((_, top)) = there else { return Grain { tone: -DARK as i8, ..GAP } };
        return Grain { high: (high(top) - if broken { die(0, DROPS + 1) } else { 0 }).clamp(-LOW, HIGH) as i8, tone: (one.tone([x, y, (top - 1).max(0) / PART]).min(0) - SEEPS) as i8, of: Some((b.id, b.of)) };
    }
    let Some(top) = one.column(x, y).map(|c| c.1).filter(|t| high(*t) > -LOW) else { return between(look, b, u, v, -LOW) };
    // It grows on over the edge of what it grows beside.
    if look == Biome::Moss && high(top) < 0 && damp(u, v) > COURSE_MOSS + 8 { return between(look, b, u, v, high(top) - 2); }
    Grain { high: high(top).clamp(-LOW, HIGH) as i8, tone: (one.tone([x, y, (top - 1).max(0) / PART]) + b.worn) as i8, of: Some((b.id, b.of)) }
}
/// A grate: a frame, and bars across with what is under them to be seen between.
pub(crate) fn grate(look: Biome, b: &Bed, u: i32, v: i32) -> Grain {
    let p = [u - b.from[0], v - b.from[1]];
    let rim = (0..2).map(|k| p[k].smaller(b.to[k] - b.from[k] - 1 - p[k])).min().unwrap_or(0);
    let iron = |high: i32| Grain { high: high as i8, tone: (within(hash(u / 2, v / 2, 0, 97), 4) - 2) as i8, of: Some((b.id, Stuff::Iron)) };
    if rim < GRATE.0 { return iron(1 - (rim == 0) as i32 * 2); }
    if (p[1 - b.along as usize] - GRATE.0).rem_euclid(GRATE.1) >= GRATE.1 - GRATE.2 { return iron(-1); }
    let fleck = within(hash(u / 2, v / 2, 1, 97), 5);
    if look == Biome::Ember { Grain { high: -LOW as i8, tone: (fleck - 2) as i8, of: Some((b.id, Stuff::Ember)) } } else { Grain { high: -LOW as i8, tone: -8, of: Some((b.id, Stuff::Earth)) } }
}
/// Moss on what is of stone: where it is damp, and sooner in a joint than on a face.
pub(crate) fn grown(b: &Bed, g: Grain, u: i32, v: i32) -> Grain {
    let wet = damp(u, v);
    if wet <= COURSE_MOSS + if g.of.is_some() { 6 } else { -10 } { return g; }
    let fleck = within(hash(u, v, 0, 98), 3);
    Grain { high: (g.high as i32 + fleck).clamp(-LOW, HIGH.larger(g.high as i32)) as i8, tone: (fleck - 3) as i8, of: Some((b.id, Stuff::Creeper)) }
}
/// Whether a plate overhead is a grate, for the flues go on over the rooms.
pub(crate) fn vent(b: &Bed) -> bool { within(hash(b.id as i32, 32, 0, 95), VENTS) == 0 }
/// A plate of iron: flat, with a seam round it, its rivets along the seam, and darker where it rusts.
pub(crate) fn plate(b: &Bed, u: i32, v: i32) -> Grain {
    let (p, size) = ([u - b.from[0], v - b.from[1]], [b.to[0] - b.from[0], b.to[1] - b.from[1]]);
    let rim = (0..2).map(|k| p[k].smaller(size[k] - 1 - p[k])).min().unwrap_or(0);
    let of = Some((b.id, Stuff::Iron));
    if rim == 0 { return Grain { high: -3, tone: -4, of }; }
    let head = rim == RIVET.0 && (p[0] + p[1]).rem_euclid(RIVET.1) == 0;
    Grain { high: (b.up + head as i32 * 2) as i8, tone: (damp(u, v) / 20 - 3 + head as i32) as i8, of }
}
