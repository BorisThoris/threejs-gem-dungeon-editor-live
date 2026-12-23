//! What is underfoot and overhead, by way of building. `u` runs east and `v` north, so that the light falls as on a wall.

use super::looks::{beam, bricks, cell, g, girder, rivet, round, skull, wear, with};
use super::*;

/// Signed distance from the nearest of the lines `every` grains apart, the first at `at`; and which that is.
fn rung(k: i32, every: i32, at: i32) -> (f32, i32) { let n = (k - at + every / 2).div_euclid(every); ((k - at - n * every) as f32 + 0.5, n.rem_euclid(ROUND / every)) }

/// Paving of mixed sizes on a grid of cells, laid greedily, so that no joint runs on for long: whose each cell is, and each
/// stone's west and south edge and size.
struct Paved { of: Vec<u8>, stones: Vec<[i32; 4]> }
const CELL: i32 = 12;
fn paved() -> &'static Paved {
    static IT: OnceLock<Paved> = OnceLock::new();
    IT.get_or_init(|| {
        const N: i32 = ROUND / CELL;
        const SIZES: [(i32, i32); 8] = [(3, 2), (2, 2), (2, 1), (2, 3), (1, 2), (3, 3), (2, 2), (1, 1)];
        let mut p = Paved { of: vec![0; (N * N) as usize], stones: vec![] };
        for i in 0..N * N {
            let k = (i * 37 + 11) % (N * N);
            if p.of[k as usize] != 0 { continue; }
            let from = (dice(k, 0, 301) * SIZES.len() as f32) as usize;
            for q in 0..=SIZES.len() {
                let (w, t) = if q == SIZES.len() { (1, 1) } else { SIZES[(from + q) % SIZES.len()] };
                let cells: Vec<usize> = (0..w * t).map(|c| (((k / N + c / w) % N) * N + (k % N + c % w) % N) as usize).collect();
                if cells.iter().any(|c| p.of[*c] != 0) { continue; }
                p.stones.push([k % N * CELL, k / N * CELL, w * CELL, t * CELL]);
                for c in cells { p.of[c] = p.stones.len() as u8; }
                break;
            }
        }
        p
    })
}
fn slab(u: i32, v: i32) -> Cut {
    let p = paved();
    let id = p.of[(cell(v) / CELL * (ROUND / CELL) + cell(u) / CELL) as usize];
    let s = p.stones[id as usize - 1];
    let (x, y) = ((cell(u) - s[0]).rem_euclid(ROUND), (cell(v) - s[1]).rem_euclid(ROUND));
    let (r, t) = (s[2] - x, s[3] - y);
    let mut edge = x.min(y).min(r).min(t);
    let near = (x > r) as i32 + 2 * (y > t) as i32;
    if edge > 0 && ((x.min(r) + y.min(t)) as f32) < 2.4 + 1.8 * dice(id as i32, near, 302) { edge -= 1; }
    Cut { stone: id as u16, edge, hair: false, out: 0., up: 0. }
}
/// A flat stone: its own tone and tilt, worn, pitted and cracked.
fn trodden(s: &Cut, u: i32, v: i32, of: Of) -> Bit {
    let w = wear(u, v, 311);
    if s.edge <= 0 { return Bit { of: Of::Mortar, stone: 0, high: -0.2, tone: w * 0.6 - 0.6 }; }
    let crack = (noise(u, v, 13, 13, 312) + 0.35 * noise(u, v, 40, 40, 313) - 0.67).abs() < 0.016 && noise(u, v, 7, 7, 314) < 0.4;
    let pit = noise(u, v, 64, 64, 315) > 0.87;
    let down = if crack { 1.3 } else if pit { 0.7 } else { 0. };
    let broad = noise(u, v, 7, 7, 316) - 0.5;
    g(of, 2000 + s.stone as i32, if s.edge == 1 { 1.3 } else { 2.2 } - down, (dice(s.stone as i32, 3, 317) - 0.5) * 1.2 + w * 0.9 + broad - down * 0.7)
}
/// Rounded stones set by eye, `n` to a page each way.
fn cobbles(u: i32, v: i32, n: i32, seed: u32, of: Of) -> Bit {
    let (id, edge) = heap(u, v, n, n, seed);
    let e = if edge < 0.6 { 0 } else if edge < 1.6 { 1 } else { 2 };
    trodden(&Cut { stone: id, edge: e, hair: false, out: 0., up: 0. }, u, v, of)
}
/// Planks that lie east to west, `wide` grains across.
fn planks(u: i32, v: i32, wide: i32, seed: u32) -> Bit {
    let (row, y) = (cell(v) / wide, cell(v) % wide);
    let long = 64;
    let at = cell(u) + (dice(row, 0, seed) * 64.) as i32;
    let (k, x) = (at % ROUND / long, at % ROUND % long);
    let id = row * 4 + k;
    let own = dice(id, 1, seed);
    if x == 0 || y == 0 { return Bit { of: Of::Wood, stone: 0, high: 0., tone: -1.5 }; }
    let grain = noise(u, v * 4, 22, 192, seed + 1 + (id % 5) as u32) - 0.5;
    let knot = { let (a, b) = (x as f32 - 6. - dice(id, 2, seed) * 50., y as f32 - wide as f32 / 2.); (a * a * 0.4 + b * b).sqrt() };
    let b = g(Of::Wood, 3000 + id, 1.4 + grain * 0.8, (own - 0.5) * 1.1 + if grain > 0.2 { 0.4 } else if grain < -0.22 { -0.8 } else { 0. } + if knot < 0.9 { -1.4 } else if knot < 1.9 { 0.5 } else { 0. });
    with(b, ((x == 2 || x == long - 2) && y == wide / 2).then_some((0.5, -1.4)))
}

pub fn paving(look: usize, u: i32, v: i32) -> Bit {
    match look {
        0 => {
            // Iron straps let into the planks, where the carts ran.
            let d = rung(v, 96, 40).0;
            if d.abs() < 3. { return with(g(Of::Iron, 3900, 2. + (3. - d.abs()).min(1.), wear(u, v, 321) * 1.6 - 0.2), rivet((cell(u) % 24 - 7) as f32, d, 1.1)); }
            let mut b = planks(u, v, 8, 322);
            if noise(u, v, 6, 6, 324) * 0.7 + noise(u, v, 24, 24, 325) * 0.4 > 0.74 { b.tone -= 0.8; }
            b
        }
        1 => trodden(&slab(u, v), u, v, Of::Stone),
        2 => cobbles(u, v, 13, 331, Of::Stone),
        3 => {
            // Tile laid true and then drowned: a star in every fourth square, some gone, a drain here and there.
            let (du, dv) = (rung(u, 96, 72).0, rung(v, 96, 24).0);
            let far = long(du, dv);
            if far < 9. {
                if far > 7. { return g(Of::Bronze, 3910, 2.2 + round(far - 8., 1.2), 0.5); }
                return if (cell(u) % 3) == 0 { g(Of::Iron, 3911, 0.6, 0.) } else { Bit { of: Of::Dark, stone: 0, high: -3., tone: -1. } };
            }
            let (i, j, x, y) = (cell(u) / 12, cell(v) / 12, cell(u) % 12, cell(v) % 12);
            let id = j * 16 + i;
            let own = dice(id, 0, 341);
            if own > 0.955 { return Bit { of: Of::Mortar, stone: 0, high: -0.9 + wear(u, v, 342), tone: -0.2 }; }
            if x == 0 || y == 0 { return Bit { of: Of::Tile, stone: 0, high: 0., tone: -1.6 }; }
            let (a, b) = (rung(u, 48, 24).0.abs(), rung(v, 48, 24).0.abs());
            let star = (a + b - 14.5).abs() < 2. || a.max(b) < 4. && a + b < 6.5;
            let slime = noise(u, v, 7, 7, 343) * 0.75 + noise(u, v, 30, 30, 344) * 0.35 > 0.66;
            let crack = (noise(u, v, 13, 13, 345) - 0.6).abs() < 0.012;
            let lean = ((x - 6) as f32 * (own - 0.5) + (y - 6) as f32 * (dice(id, 1, 341) - 0.5)) * 0.08;
            g(if star { Of::Pale } else { Of::Tile }, 3000 + id, if x.min(y).min(12 - x).min(12 - y) == 1 { 1. } else { 1.6 } + lean - if crack { 0.9 } else { 0. },
                (dice(id, 2, 341) - 0.5) * 0.9 - 0.4 - if star { 0.7 } else { 0. } - if slime { 0.9 } else { 0. } - if crack { 0.9 } else { 0. })
        }
        4 => {
            let (a, b) = (rung(u, 96, 36).0, rung(v, 96, 60).0);
            let far = a.abs().max(b.abs());
            if far < 12. {
                // A grate over the flues, and little fire left in them.
                if far > 9.5 { return with(g(Of::Iron, 3920, 2.6, 0.4), rivet(a.abs() - 10.5, b.abs() - 10.5, 1.)); }
                return if (a + 0.5) as i32 % 4 == 0 { g(Of::Iron, 3921, 1.2, -0.1) } else { g(Of::Glow, 3922, -4., 0.9 - far * 0.14 + wear(u, v, 351)) };
            }
            let row = cell(v) / 12;
            let x = (cell(u) + 12 * (row & 1)) % ROUND;
            let (tx, ty, id) = (x % 24, cell(v) % 12, row * 8 + x / 24);
            if tx == 0 || ty == 0 { return Bit { of: Of::Soot, stone: 0, high: -0.3, tone: wear(u, v, 352) }; }
            let w = wear(u, v, 353);
            let line = (noise(u, v, 8, 8, 354) + 0.3 * noise(u, v, 30, 30, 355) - 0.65).abs();
            let much = noise(u, v, 6, 6, 356) > 0.45;
            if much && line < 0.014 { return Bit { of: Of::Rust, stone: 0, high: -1., tone: -1.2 }; }
            g(if much && line < 0.045 { Of::Rust } else { Of::Brick }, 3000 + id, if tx.min(ty).min(24 - tx).min(12 - ty) == 1 { 1.2 } else { 1.9 } + w, (dice(id, 4, 357) - 0.5) * 1.2 + w * 1.2 - if much && line < 0.045 { 0.7 } else { 0. })
        }
        _ => {
            // Chips of bone set in rings among chips of slate, and a skull let in at the middle of each.
            let (a, b) = (rung(u, 96, 48).0, rung(v, 96, 48).0);
            if let Some((up, t)) = skull(a, -b, 8., 0.6) { return g(Of::Bone, 3930, 1. + up * 0.4, t + 0.2); }
            let (id, edge) = heap(u, v, 44, 44, 361);
            let r = long(a, b);
            let pale = (r - 37.).abs() < 3. || (r - 13.5).abs() < 2.6 || r > 17. && r < 34. && (a.abs() < 2.5 || b.abs() < 2.5 || (a.abs() - b.abs()).abs() < 3.);
            let gone = noise(u, v, 9, 9, 362) > 0.78;
            if edge < 0.45 { return Bit { of: Of::Mortar, stone: 0, high: 0., tone: -0.9 }; }
            g(if pale && !gone { Of::Bone } else { Of::Pale }, 4000 + id as i32, 1.2, (dice(id as i32, 1, 363) - 0.5) * 1.1 - if gone { 0.8 } else { 0. } - if pale && !gone { 0.2 } else { 0.7 })
        }
    }
}

pub fn ceiling(look: usize, u: i32, v: i32) -> Bit {
    match look {
        0 => {
            let ((d, k), (e, n)) = (rung(v, 96, 12), rung(u, 48, 12));
            if d.abs() < 7.5 { return with(beam(u, d, 7.5, 9., 60 + k), rivet(e.abs() - 2.5, d.abs() - 3., 1.1).filter(|_| e.abs() < 5.)); }
            if e.abs() < 5. { return beam(v, e, 5., 5., 64 + n); }
            let mut b = planks(u, v, 10, 371);
            b.tone -= 0.5 + (1. - (d.abs() - 7.5) / 6.).clamp(0., 1.) * 0.8;
            b
        }
        1 => {
            // Coffers between ribs, a boss where the ribs cross.
            let (a, b) = (rung(u, 48, 0).0, rung(v, 48, 0).0);
            let knob = long(a, b);
            if knob < 7. { let petal = knob > 2.6 && (a.abs() < 0.8 || b.abs() < 0.8 || (a.abs() - b.abs()).abs() < 0.9); return g(Of::Stone, 3940, 9. + round(knob, 7.) * 0.5 - if petal { 1.3 } else { 0. }, 0.7 - if petal { 1. } else { 0. }); }
            let d = a.abs().min(b.abs());
            if d < 5. { let along = if a.abs() < b.abs() { v } else { u }; let j = along.rem_euclid(BLOCK) == 0; return g(Of::Stone, 3950 + along.rem_euclid(48) / 12, 6. + (5. - d).min(1.4) - if d < 1. { 1. } else { 0. } - if j { 1. } else { 0. }, 0.2 + wear(u, v, 372) * 1.1 - if j { 0.9 } else { 0. }); }
            if d < 8.5 { return g(Of::Stone, 3945, 3.4 - if d > 7. { 0.8 } else { 0. }, -0.1); }
            let b = cobbles(u, v, 11, 373, Of::Stone);
            Bit { tone: b.tone - 0.6, ..b }
        }
        2 => { let b = cobbles(u, v, 10, 381, Of::Stone); Bit { tone: b.tone - 0.4, ..b } }
        3 => {
            let (a, b) = (rung(u, 96, 0).0, rung(v, 48, 0).0);
            let rib = |along: i32, d: f32, half: f32, out: f32| { let j = along.rem_euclid(BLOCK) == 0; g(Of::Stone, 3960 + along.rem_euclid(96) / 12, out + (half - d.abs()).min(1.6) - if j { 1.2 } else { 0. }, wear(u, v, 391) * 1.3 + 0.2 - if j { 0.9 } else { 0. }) };
            if a.abs() < 7. { return rib(v, a, 7., 7.); }
            if b.abs() < 4. { return rib(u, b, 4., 4.5); }
            // A bronze main slung under the tile.
            let (p, f) = (rung(u, 96, 30).0, rung(v, 48, 24).0.abs() < 2.);
            if p.abs() < 4. { return g(if noise(u, v, 14, 14, 392) > 0.62 { Of::Verdigris } else { Of::Bronze }, 3970 + f as i32, 6. + round(p, 4.) + if f { 1.2 } else { 0. }, wear(u, v, 393) * 1.4 - 0.2); }
            let (x, y, id) = (cell(u) % 6, cell(v) % 6, cell(v) / 6 * 32 + cell(u) / 6);
            if x == 0 || y == 0 { return Bit { of: Of::Tile, stone: 0, high: 0., tone: -2.2 }; }
            if dice(id, 0, 394) > 0.95 { return Bit { of: Of::Mortar, stone: 0, high: -0.6, tone: -0.8 }; }
            let lime = noise(u, v, 12, 12, 395);
            g(Of::Tile, 3000 + id, if x == 1 || y == 1 || x == 5 || y == 5 { 0.8 } else { 1.3 }, (dice(id, 1, 394) - 0.5) * 0.9 - 0.7 + if lime > 0.74 { 1.1 } else if lime < 0.25 { -0.7 } else { 0. })
        }
        4 => {
            let (a, b) = (rung(u, 48, 0).0, rung(v, 96, 0).0);
            if b.abs() < 7. { return girder(u, b, 7., 8., 11); }
            if a.abs() < 5. { return girder(v, a, 5., 5., 12); }
            let ((c, i), (d, j)) = (rung(u, 48, 24), rung(v, 48, 24));
            // Slots with what is left of the fire on the other side of them.
            if dice(i, j, 401) > 0.55 && c.abs() < 10. && d.abs() < 9. { return if (d + 9.) as i32 % 6 < 2 && c.abs() < 8. { g(Of::Glow, 3980, -3., 0.2 - c.abs() * 0.08) } else { g(Of::Iron, 3981, 1.5, 0.) }; }
            let old = noise(u, v, 9, 9, 402) - 0.5 + 0.3 * (noise(u, v, 48, 48, 403) - 0.5);
            let seam = c.abs() > 18. || d.abs() > 22.5;
            let b = g(if old > 0.24 { Of::Rust } else { Of::Iron }, 3982 + i + j * 4, if seam { -0.8 } else { 0.5 }, old * 1.6 - 0.3 - if seam { 0.8 } else { 0. });
            if seam { b } else { with(b, rivet(c.abs() - 16., d.abs() - 20., 1.)) }
        }
        _ => {
            // The inside of something very large: a spine, and ribs off either side of it.
            let a = rung(u, 96, 48).0;
            let y = rung(v, 12, 0).0;
            let w = 7. - 2.6 * ((y.abs() - 3.) / 3.).clamp(0., 1.);
            if a.abs() < w { return g(Of::Bone, 3990 + cell(v) / 12, 7. + round(a, w) * 0.7 - (y.abs() - 3.5).max(0.) * 1.4 + if a.abs() < 1.2 { 1.4 } else { 0. }, wear(u, v, 411) * 1.2 - 0.1); }
            let bent = v + (0.008 * a * a) as i32;
            let (r, k) = rung(bent, 12, 6);
            let half = (u.rem_euclid(ROUND) / 48) & 3;
            let thick = 3.4 - 0.026 * a.abs() + 0.6 * (dice(k, half, 412) - 0.5);
            let gone = dice(k, half, 413) > 0.86 && a.abs() > 22.;
            if r.abs() < thick && !gone { return g(Of::Bone, 3000 + k * 4 + half, 4. + round(r, thick) - a.abs() * 0.05, wear(u, v, 414) * 1.2 - 0.4); }
            let q = noise(u, v, 20, 20, 415) - 0.5;
            Bit { of: Of::Pale, stone: 1, high: q * 2., tone: q * 1.5 - 1.9 }
        }
    }
}
/// Under paving is its bed, and over a ceiling the ground: no wall has two faces there.
pub fn beyond(look: usize, u: i32, v: i32, deep: Deep) -> Bit {
    match (look, deep) { (0, Deep::Body) => { let b = planks(u, v, 8, 322); Bit { of: Of::Split, ..b } } (4, Deep::Body) => bricks(u, v), (_, Deep::Body) => fill(u, v, Deep::Core), _ => fill(u, v, Deep::Earth) }
}
