//! How the other five build: timber and its infill, field stone, tile over masonry, brick between girders, and the dead.
//! Everything is told in grains from the world's level ground, `z`, and along the wall, `u`.

use crate::same::Alike;
use super::*;

/// Where the level of the world is on a page.
pub const LEVEL: i32 = BLOCK * 2;
const HEAD: i32 = BAND * BLOCK - LEVEL;

pub fn cell(u: i32) -> i32 { u.rem_euclid(ROUND) }
pub fn g(of: Of, stone: i32, high: f32, tone: f32) -> Bit { Bit { of, stone: 1 + stone.rem_euclid(60000) as u16, high, tone } }
pub fn round(d: f32, r: f32) -> f32 { (r * r - d * d).larger(0.).sqrt() }
pub fn wear(u: i32, v: i32, seed: u32) -> f32 { noise(u, v, 40, 40, seed) - 0.5 }
/// A rivet or a nail at a place: how much it adds in height and in light, or the dark about it.
pub fn rivet(dx: f32, dy: f32, r: f32) -> Option<(f32, f32)> { let d = long(dx, dy); (d < r + 0.7).then(|| if d < r { (round(d, r) + 0.6, 0.8) } else { (0., -0.9) }) }
pub fn with(b: Bit, r: Option<(f32, f32)>) -> Bit { r.map_or(b, |(h, t)| Bit { high: b.high + h, tone: b.tone + t, ..b }) }

/// A squared beam: `along` it and `d` across from its middle, `half` as wide as that is twice.
pub fn beam(along: i32, d: f32, half: f32, out: f32, id: i32) -> Bit {
    let grain = noise(along, (d * 2.) as i32 + id * 37, 9, 96, 101) - 0.5;
    let split = (d - 1. - 2. * (noise(along, id * 11, 12, 4, 102) - 0.5)).abs() < 0.6 && noise(along, id * 5, 7, 4, 103) > 0.55;
    let edge = half - d.abs();
    g(Of::Wood, 900 + id, out + (edge.smaller(1.6)) + grain * 0.6 - if split { 1.2 } else { 0. }, 0.3 + grain * 1.6 - if split { 1.2 } else { 0. })
}
/// Boards that stand upright, six grains wide, butted where one was too short.
fn boards(u: i32, v: i32) -> Bit {
    let (n, x) = (cell(u) / 6, cell(u) % 6);
    let long = 36 + 12 * (dice(n, 0, 111) * 4.) as i32;
    let at = cell(v) + (dice(n, 1, 111) * 16.) as i32 * 12;
    let (k, y) = (at / long, at % long);
    let id = n * 16 + k;
    let own = dice(id, 2, 112);
    if own > 0.965 { return Bit { of: Of::Dark, stone: 0, high: -3., tone: 0. }; }
    if x == 0 || y == 0 { return Bit { of: Of::Wood, stone: 0, high: 0., tone: -1.6 }; }
    let grain = noise(u * 4, v, 192, 22, 113 + (id % 5) as u32) - 0.5;
    let knot = { let (a, b) = (x as f32 - 3., y as f32 - 4. - own * (long - 8) as f32); (a * a + b * b * 0.4).sqrt() };
    let b = g(Of::Wood, id, 1.4 + grain * 0.8, (own - 0.5) * 1.3 - 0.4 + if grain > 0.2 { 0.4 } else if grain < -0.22 { -0.8 } else { 0. } + if knot < 0.9 { -1.4 } else if knot < 1.9 { 0.5 } else { 0. });
    with(b, (y == 2 && x == 3).then_some((0.5, -1.2)))
}
fn dressed(s: &Cut, u: i32, v: i32, of: Of, out: f32) -> Bit {
    let w = wear(u, v, 121);
    if s.edge <= 0 { return Bit { of: Of::Mortar, stone: 0, high: out - 0.3, tone: w * 0.6 - 0.5 }; }
    let own = dice(s.stone as i32, 3, 40);
    let crack = (noise(u, v, 13, 17, 122) + 0.35 * noise(u, v, 40, 46, 123) - 0.67).abs() < 0.016;
    let pit = noise(u, v, 64, 64, 124) > 0.87;
    let down = if crack { 1.2 } else if pit { 0.7 } else { 0. };
    g(of, s.stone as i32, out + if s.edge == 1 { 1.3 } else { 2.2 } - down, (own - 0.5) * 1.2 + w * 1.1 - down * 0.7 - if s.hair { 0.8 } else { 0. })
}
/// Bricks a block long and half a block high, every other row half a brick along.
pub fn bricks(u: i32, v: i32) -> Bit {
    let row = cell(v) / 6;
    let (x, y) = ((cell(u) + 6 * (row & 1)) % 12, cell(v) % 6);
    let id = row * 16 + (cell(u) + 6 * (row & 1)) % ROUND / 12;
    if x == 0 || y == 0 { return Bit { of: Of::Soot, stone: 0, high: -0.4, tone: wear(u, v, 131) }; }
    let edge = x.smaller(12 - x).smaller(y).smaller(6 - y);
    let w = wear(u, v, 132);
    g(Of::Brick, id, if edge == 1 { 1.2 } else { 1.9 } + w, (dice(id, 4, 133) - 0.5) * 1.5 + w * 1.2)
}
/// An iron girder: flanges down both edges, rivets along the web. `d` across from its middle.
pub fn girder(along: i32, d: f32, half: f32, out: f32, id: i32) -> Bit {
    let lip = d.abs() > half - 2.;
    let old = noise(along, (d * 3.) as i32 + id * 50, 18, 40, 141) - 0.5 + 0.3 * (noise(along, (d * 3.) as i32 + id * 50, 64, 64, 142) - 0.5);
    let b = g(if old > 0.2 { Of::Rust } else { Of::Iron }, 1200 + id, out + if lip { 2.4 } else { 0. }, old * 1.6 + if lip { 0.6 } else { -0.3 });
    if lip { b } else { with(b, rivet((along.rem_euclid(8) - 4) as f32, d.abs() - (half - 4.).larger(0.), 1.1)) }
}
/// The angle of a place above the middle of an arch, near enough for its joints: 0 to the right, a half turn to the left.
fn turn(x: f32, up: f32) -> f32 {
    let small = |t: f32| t * (0.9724 - 0.1919 * t * t);
    if x.abs() <= up { std::f32::consts::FRAC_PI_2 - small(x / up) } else if x > 0. { small(up / x) } else { std::f32::consts::PI + small(up / x) }
}
/// A skull face on, `r` grains to the cheekbones; `b` is down.
pub fn skull(a: f32, b: f32, r: f32, own: f32) -> Option<(f32, f32)> {
    let (a, b) = (a / r, b / r);
    let jaw = a.abs() < 0.55 && (0.3..1.18).contains(&b);
    let d = long(a, b * if b > 0. { 1.12 } else { 0.98 });
    if d > 1. && !jaw { return None; }
    let eye = long((a.abs() - 0.42) / 0.27, (b - 0.1) / 0.27) < 1.;
    let nose = a.abs() < 0.13 && (0.38..0.62).contains(&b);
    let teeth = b > 0.82 && (a * r).floor() as i32 & 1 == 0;
    Some(((1.15 - d * d * 0.8).larger(0.2) * r * 0.7 - if eye || nose { r * 0.5 } else { 0. }, if eye || nose { -3. } else if teeth { -1.5 } else { (own - 0.5) * 0.9 }))
}

/// The face of a wall of each look; Stone has its own.
pub fn face(look: usize, u: i32, v: i32) -> Bit {
    let (z, c, y, x) = (v - LEVEL, v.div_euclid(BLOCK), v.rem_euclid(BLOCK), cell(u) % BLOCK);
    let foot = (z as f32 / 20.).clamp(0., 1.) - 1.;
    let mut b = match look {
        0 => timber(u, v, z, c, y),
        2 => {
            // Whatever the fields gave, laid by eye: no piers, and one straight course to bear the roof.
            if c == BAND { dressed(&cut(u, v, 1), u, v, Of::Stone, 2.) } else { dressed(&cut(u, v, 2), u, v, Of::Stone, 0.) }
        }
        3 => cistern(u, v, z, c, y),
        4 => ember(u, v, z, c, y, x),
        _ => bone(u, v, z, c, y, x),
    };
    if b.of != Of::Glow { b.tone += foot * 0.9; }
    b
}

fn timber(u: i32, v: i32, z: i32, c: i32, y: i32) -> Bit {
    let (bay, a) = (cell(u) / 48, cell(u) % 48);
    let post = a < BLOCK;
    if c == BAND {
        let d = y as f32 - 5.5;
        if post { return with(g(Of::Iron, 1190 + bay, 8., wear(u, v, 151) * 1.4), rivet((a - 6).abs() as f32 - 3.5, d.abs() - 3.5, 1.1)); }
        return beam(u, d, 6., 6., 30);
    }
    if post { return beam(v, a as f32 - 5.5, 6., 4., bay); }
    if c == PLINTH { return dressed(&cut(u, v, 1), u, v, Of::Stone, 2.); }
    let a = a - BLOCK;
    if z > 0 && z < HEAD {
        // A brace from the foot of one post to the head of the next.
        if bay % 2 == 1 {
            let run = if bay == 1 { a } else { 35 - a } as f32;
            let d = (z as f32 - 12. - run * 48. / 36.) * 0.6;
            if d.abs() < 3.5 { return beam(v, d, 3.5, 3., 40 + bay); }
        }
        // The boards are gone here, and what they held back is not.
        if bay == 3 { let b = behind(0, u, v, if noise(u, v, 13, 15, 152) > 0.56 { Deep::Earth } else { Deep::Core }); return Bit { high: b.high - 2., tone: b.tone + 0.9, ..b }; }
        if z >= HEAD - 5 { let b = boards(u, v); return Bit { tone: b.tone - 0.7, ..b }; }
    }
    boards(u, v)
}

fn cistern(u: i32, v: i32, z: i32, c: i32, y: i32) -> Bit {
    if pier(u.div_euclid(BLOCK)) { return dressed(&cut(u, v, 0), u, v, Of::Stone, 4.); }
    // The main, on brackets.
    let (d, f) = (z as f32 + 0.5 - (HEAD + BLOCK + 6) as f32, (cell(u) % 48 - 18).abs());
    let r = if f < 2 { 4.8 } else { 3.6 };
    if d.abs() < r { return g(if noise(u, v, 18, 24, 161) > 0.6 { Of::Verdigris } else { Of::Bronze }, 1300 + (f < 2) as i32, 5. + round(d, r), wear(u, v, 162) * 1.4 - 0.1); }
    if c == BAND {
        // A running wave in stone and gilt.
        if y == 0 || y >= 10 { return g(Of::Stone, 1310, if y == 0 { 1. } else { 3.4 }, if y == 11 { 1.2 } else { 0.3 }); }
        let (a, b) = ((cell(u) % BLOCK) as f32 - 5.5, y as f32 - 5.);
        let curl = { let r = long(a, b); (2.4..3.7).contains(&r) && !(a > 0. && b < 0.) || r < 0.9 || y == 1 };
        return if curl { g(Of::Bronze, 1311, 2.4, 0.9) } else { g(Of::Glaze, 1312, 0.6, wear(u, v, 163) - 0.2) };
    }
    let (row, ty) = (cell(v) / 6, cell(v) % 6);
    let along = (cell(u) + 3 * (row & 1)) % ROUND;
    let (id, tx) = (row * 16 + along / BLOCK, along % BLOCK);
    // One gone here and there, and the bed it lay in.
    if dice(id, 5, 164) > 0.955 { return Bit { of: Of::Mortar, stone: 0, high: -1.2 + wear(u, v, 165), tone: -0.4 }; }
    if tx == 0 || ty == 0 { return Bit { of: Of::Tile, stone: 0, high: 0.3, tone: -1.3 }; }
    // Lime has run down it, and it was under water once.
    let run = if noise(u, 1, 50, 1, 166) > 0.76 && z < HEAD && z > HEAD - (68. * noise(u, 1, 19, 1, 167)) as i32 { 0.9 } else { 0. };
    let line = 16 + (3. * (noise(u, 0, 16, 1, 168) - 0.5)) as i32;
    let wet = if z < line { -0.9 } else if z < line + 2 { 1. } else { 0. };
    g(if z < line && noise(u, v, 40, 40, 169) > 0.66 { Of::Slime } else { Of::Tile }, id, if tx.smaller(12 - tx).smaller(ty).smaller(6 - ty) == 1 { 1. } else { 1.5 }, (dice(id, 6, 170) - 0.5) * 1.3 + run + wet)
}

fn ember(u: i32, v: i32, z: i32, c: i32, y: i32, x: i32) -> Bit {
    if c == BAND { return girder(u, y as f32 - 5.5, 6., 7., 1); }
    let (bay, a) = (cell(u) / 48, cell(u) % 48);
    if a < BLOCK { return girder(v, a as f32 - 5.5, 6., 5., 2 + bay); }
    let a = a as f32 - 29.5;
    if c == PLINTH { let e = x == 0 || y == 0; return g(Of::Iron, 1210 + cell(u) / BLOCK, if e { 1. } else { 2.4 }, wear(u, v, 171) * 1.3 + if y == 11 { 0.8 } else { 0. } - if e { 0.8 } else { 0. }); }
    if bay == 1 && z > 0 && z < HEAD {
        // A stoke-hole: teeth in an iron mouth, and little fire left behind them.
        let (p, q) = (a.abs() / 12.5, (z as f32 + 0.5 - 33.) / 14.5);
        let r = (p * p * p * p + q * q * q * q).sqrt().sqrt();
        if r < 1.24 {
            if r > 1. { return with(g(Of::Iron, 1230, 4.5, 0.5), rivet((u.rem_euclid(7) - 3) as f32, (z.rem_euclid(7) - 3) as f32, 0.9)); }
            let bar = (a + 60.).rem_euclid(6.) - 3.;
            return if bar.abs() < 1.1 { g(Of::Iron, 1231, 2.4, -0.4) } else { g(Of::Glow, 1232, -4., 1.9 - r * 1.5 - (z - 20) as f32 * 0.05 + wear(u, v, 172)) };
        }
    }
    if bay == 3 && z > 0 && z < HEAD {
        // Sheets of plate, a tile high, riveted where they meet.
        let (py, px) = (z.rem_euclid(24), a.abs());
        let seam = py == 0 || !(0.6..17.4).contains(&px);
        let b = g(if noise(u, v, 14, 14, 173) > 0.66 { Of::Rust } else { Of::Iron }, 1240 + z / 24, if seam { 0. } else { 1.8 }, (noise(u, v, 18, 18, 174) - 0.5) * 1.7 - if seam { 1. } else { 0.2 });
        return if seam { b } else { with(b, rivet((cell(u) % 6 - 3) as f32, (py.smaller(24 - py) - 3) as f32, 1.)) };
    }
    // Heat has cracked it, long ago: dull rust along the cracks, and no light in them.
    let b = bricks(u, v);
    let line = (noise(u, v, 9, 11, 175) + 0.3 * noise(u, v, 30, 30, 176) - 0.65).abs();
    let much = noise(u, v, 6, 6, 177);
    if much > 0.45 && line < 0.014 { Bit { of: Of::Rust, stone: 0, high: -1., tone: -1.2 } } else if much > 0.45 && line < 0.05 && b.stone > 0 { Bit { of: Of::Rust, tone: b.tone * 0.5 - 0.6, ..b } } else { b }
}

fn bone(u: i32, v: i32, z: i32, c: i32, y: i32, x: i32) -> Bit {
    if c == BAND {
        // Shin-bones side by side between two mouldings.
        if y == 0 { return g(Of::Pale, 1400, 1., -0.8); }
        if y == 1 || y >= 10 { return g(Of::Pale, 1400, 4.4, if y == 11 { 1. } else { 0.3 }); }
        let (n, t) = (cell(u) / 4, cell(u) % 4);
        let knob = !(4..=7).contains(&y);
        return if t == 0 { g(Of::Dark, 1401, 0., 0.) } else { g(Of::Bone, 1410 + n, 2. + if t == 2 { 1. } else { 0.3 } + if knob { 0.6 } else { 0. }, (dice(n, 7, 181) - 0.5) * 1.3 + if t == 1 { 0.3 } else if t == 3 { -0.5 } else { 0.2 }) };
    }
    // Arched niches between piers of a block, racked with the dead.
    let (bay, a) = (cell(u) / 48, (cell(u) % 48) as f32 - 23.5);
    let top = 46. + 12. * (1. - (a / 17.) * (a / 17.)).larger(0.).sqrt();
    let h = z as f32 + 0.5;
    let inside = (17. - a.abs()).smaller(h - 12.).smaller((top - h) * 0.8);
    if inside > 0. {
        let dark = Bit { of: Of::Dark, stone: 0, high: -4., tone: 0. };
        if h > 28. {
            let (row, q) = (((h - 28.) / 10.).floor(), (h - 28.).rem_euclid(10.) - 4.6);
            let k = ((a + 4.25 * (row as i32 % 2) as f32) / 8.5).round();
            let own = dice(k as i32 + bay * 9, row as i32, 182);
            let p = a + 4.25 * (row as i32 % 2) as f32 - k * 8.5;
            return if own < 0.08 { dark } else { skull(p, 0.5 - q, 4.1, own).map_or(dark, |(up, t)| g(Of::Bone, 1500 + bay * 60 + row as i32 * 9 + k as i32, -1.5 + up, t + 0.2)) };
        }
        if h > 26. { return g(Of::Pale, 1402, 1.2, 0.5); }
        // Thigh-bones, their ends out.
        let row = ((h - 12.) / 4.6).floor();
        let p = a + 2.3 * (row as i32 % 2) as f32;
        let k = (p / 4.6).round();
        let (d, own) = (long(p - k * 4.6, h - 12. - (row + 0.5) * 4.6), dice(k as i32 + bay * 13, row as i32, 183));
        return if d < 2.3 && own > 0.06 { g(Of::Bone, 1800 + bay * 60 + row as i32 * 12 + k as i32, -2. + round(d, 2.4), (own - 0.5) * 1.4 - if d < 0.9 { 1.8 } else { 0. }) } else { dark };
    }
    if inside > -3.5 {
        let seam = if h > 46. { (turn(a, h - 46.) * 18.).rem_euclid(7.) < 1. } else { y == 0 };
        return g(Of::Pale, 1403, 3. - if seam { 1.2 } else { 0. }, 0.6 - if seam { 1.3 } else { 0. });
    }
    let s = cut(u, v, 1);
    if x == 0 && s.edge > 0 { return Bit { tone: -0.6, ..dressed(&s, u, v, Of::Pale, 0.) }; }
    dressed(&s, u, v, Of::Pale, 0.)
}

/// What is behind the face of a wall of each look.
pub fn behind(look: usize, u: i32, v: i32, deep: Deep) -> Bit {
    match (look, deep) {
        // Wood, split along the grain.
        (0, Deep::Body) => {
            let long = noise(u * 3, v, 192, 16, 201);
            g(Of::Split, cell(u) / 6, long * 2., (long - 0.5) * 2.4 + (dice(cell(u), cell(v) / 9, 202) - 0.5) * 0.7)
        }
        // Courses of brick in lime, under the tile or behind the stone.
        (3, Deep::Body) => { let b = bricks(u, v); if b.stone == 0 { Bit { of: Of::Mortar, tone: 0.3, ..b } } else { Bit { of: Of::Clay, ..b } } }
        (4, Deep::Body) => { let b = bricks(u, v); Bit { tone: b.tone + if b.stone > 0 { 0.7 } else { 0. }, ..b } }
        // More of the dead, stacked with their ends out.
        (5, Deep::Body | Deep::Core) => {
            let row = cell(v) / 6;
            let p = (cell(u) + 3 * (row & 1)) % ROUND;
            let own = dice(p / 6, row, 203);
            let d = long((p % 6) as f32 - 2.5, (cell(v) % 6) as f32 - 2.5);
            if d > 2.9 || own < 0.05 { Bit { of: Of::Dark, stone: 0, high: -1.5, tone: 0. } } else { g(Of::Bone, row * 32 + p / 6, round(d, 3.), (own - 0.5) * 1.5 - if d < 1.2 { 2. } else { 0. }) }
        }
        (_, Deep::Body) => dressed(&cut(u, v, if look == 2 { 2 } else { 1 }), u, v, Of::Stone, 0.),
        _ => super::fill(u, v, deep),
    }
}
