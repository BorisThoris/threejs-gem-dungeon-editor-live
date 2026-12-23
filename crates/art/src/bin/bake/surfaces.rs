//! Seamless floors, ceilings and walls. Each is a small function from a pixel to what is there: which piece it belongs to,
//! how high that stands, how light it is and what it is made of. Slopes, joints and shading all follow from the heights.

use gem_matter::palette::*;
use crate::raster::{Frame, Px, finish, tidy};
use gem_matter::sdf::{hash, hash2, lerp, smooth, v};
use gem_art::Sprite;
use std::f32::consts::TAU;

const W: usize = 256;
/// One pixel of a surface.
#[derive(Clone, Copy)]
struct Bit { id: u16, /// In pixels.
    high: f32, /// Ramp steps from this material's middle.
    tone: f32, mat: Mat }
fn bit(id: u16, high: f32, tone: f32, mat: Mat) -> Bit { Bit { id, high, tone, mat } }

// ------------------------------------------------------------- layouts, all of which wrap
/// Smooth noise with `nx` x `ny` cells over the whole surface.
fn noise(x: f32, y: f32, h: usize, nx: i32, ny: i32, seed: u32) -> f32 {
    let (u, w) = (x / W as f32 * nx as f32, y / h as f32 * ny as f32);
    let (i, j) = (u.floor() as i32, w.floor() as i32);
    let at = |a: i32, b: i32| hash2((i + a).rem_euclid(nx), (j + b).rem_euclid(ny), seed);
    let (s, t) = (smooth(0., 1., u - i as f32), smooth(0., 1., w - j as f32));
    lerp(lerp(at(0, 0), at(1, 0), s), lerp(at(0, 1), at(1, 1), s), t)
}
/// Signed distance from the nearest of the lines `every` pixels apart, the first at `at`; and which line that is.
fn rung(x: f32, every: f32, at: f32) -> (f32, i32) { let k = ((x - at) / every).round(); (x - at - k * every, k as i32) }
/// Height of a face `half` wide with its edges knocked off over `soft` pixels.
fn face(d: f32, half: f32, soft: f32) -> f32 { smooth(0., soft, half - d.abs()) * soft }
/// Height of a round bar.
fn round(d: f32, r: f32) -> f32 { (r * r - d * d).max(0.).sqrt() }
/// Rivets `every` pixels apart on both axes: height and tone to add.
fn rivet(dx: f32, dy: f32, r: f32) -> Option<(f32, f32)> { let q = dx.hypot(dy); (q < r + 0.8).then(|| if q < r { (round(q, r) + 0.6, 0.7) } else { (0., -1.1) }) }

/// Which stone a point is on, how far in from its edge, and where it is on it.
#[derive(Clone, Copy)]
struct Stone { id: u16, edge: f32, x: f32, y: f32 }
impl Stone { fn rnd(&self, k: u32) -> f32 { hash(self.id as u32 * 97 + k * 13 + 5) } }

/// Rounded field stones: one per cell of an `nx` x `ny` grid, pushed about by `jitter`.
fn cobbles(x: f32, y: f32, h: usize, nx: i32, ny: i32, jitter: f32, seed: u32) -> Stone {
    let (cw, ch) = (W as f32 / nx as f32, h as f32 / ny as f32);
    let (i, j) = ((x / cw).floor() as i32, (y / ch).floor() as i32);
    let mut near = [(1e9f32, 0u16, 0., 0.), (1e9, 0, 0., 0.)];
    for b in -2..=2 { for a in -2..=2 {
        let (ci, cj) = ((i + a).rem_euclid(nx), (j + b).rem_euclid(ny));
        let px = ((i + a) as f32 + 0.5 + jitter * (hash2(ci, cj, seed) - 0.5) + if (j + b).rem_euclid(2) == 1 { 0.5 } else { 0. }) * cw;
        let py = ((j + b) as f32 + 0.5 + jitter * (hash2(ci, cj, seed + 1) - 0.5)) * ch;
        let d = (x - px).hypot((y - py) * cw / ch * 0.95);
        let c = (d, (cj * nx + ci) as u16 + 1, x - px, y - py);
        if d < near[0].0 { near[1] = near[0]; near[0] = c; } else if d < near[1].0 { near[1] = c; }
    } }
    Stone { id: near[0].1, edge: (near[1].0 - near[0].0) * 0.5, x: near[0].2, y: near[0].3 }
}

/// Cut stones of mixed sizes on a grid of `cell` pixels: laid greedily, so the joints never line up for long.
struct Slabs { cell: usize, nx: usize, ny: usize, at: Vec<u16>, rects: Vec<[usize; 4]> }
impl Slabs {
    /// `pick` weighs a stone's width and height in cells.
    fn new(h: usize, cell: usize, sizes: &[(usize, usize)], seed: u32) -> Slabs {
        let (nx, ny) = (W / cell, h / cell);
        let mut s = Slabs { cell, nx, ny, at: vec![0; nx * ny], rects: vec![] };
        for i in 0..nx * ny {
            // Visited in a stride that jumps about, so big stones do not all start top-left.
            let k = (i * 37 + seed as usize) % (nx * ny);
            if s.at[k] != 0 { continue; }
            let (x, y) = (k % nx, k / nx);
            let from = (hash(k as u32 * 31 + seed) * sizes.len() as f32) as usize;
            for q in 0..sizes.len() + 1 {
                let (w, t) = if q == sizes.len() { (1, 1) } else { sizes[(from + q) % sizes.len()] };
                let cells: Vec<usize> = (0..w * t).map(|c| ((y + c / w) % ny) * nx + (x + c % w) % nx).collect();
                if cells.iter().any(|&c| s.at[c] != 0) { continue; }
                s.rects.push([x, y, w, t]);
                for c in cells { s.at[c] = s.rects.len() as u16; }
                break;
            }
        }
        s
    }
    fn stone(&self, x: f32, y: f32) -> Stone {
        let c = self.cell as f32;
        let id = self.at[(y / c) as usize % self.ny * self.nx + (x / c) as usize % self.nx];
        let r = self.rects[id as usize - 1].map(|n| n as f32 * c);
        let (u, w) = ((x - r[0]).rem_euclid(self.nx as f32 * c), (y - r[1]).rem_euclid(self.ny as f32 * c));
        // Corners knocked off a little, each by its own amount.
        let (dx, dy) = (u.min(r[2] - u), w.min(r[3] - w));
        let corner = 1.5 + 2.5 * hash(id as u32 * 7 + (u > r[2] / 2.) as u32 * 2 + (w > r[3] / 2.) as u32);
        let edge = dx.min(dy).min((dx + dy - corner) * 0.7);
        Stone { id, edge, x: u - r[2] / 2., y: w - r[3] / 2. }
    }
}

/// How dark a hairline crack is here: thin where two noises cross, and only on some of the ground.
fn hairline(x: f32, y: f32, h: usize, seed: u32, how_much: f32) -> bool {
    let n = noise(x, y, h, 14, 10, seed) + 0.35 * noise(x, y, h, 40, 30, seed + 1);
    (n - 0.67).abs() < 0.018 && noise(x, y, h, 7, 5, seed + 2) < how_much
}
fn speck(x: f32, y: f32, seed: u32) -> f32 { let h = hash2(x as i32, y as i32, seed); if h > 0.985 { -0.9 } else if h < 0.012 { 0.8 } else { 0. } }

/// Cut stones in courses between the heights in `beds` (rows, from the top), about `wide` pixels each.
fn ashlar(x: f32, y: f32, beds: &[f32], wide: f32, seed: u32) -> Stone {
    let k = beds.iter().rposition(|t| y >= *t).unwrap_or(0).min(beds.len() - 2);
    let (y0, y1) = (beds[k], beds[k + 1]);
    let n = (W as f32 / wide).round() as i32;
    let cut = |i: i32| ((i as f32 + 0.5 * (k % 2) as f32 + 0.5 * (hash2(i.rem_euclid(n), k as i32, seed) - 0.5)) * W as f32 / n as f32).round();
    let i = (-2..=n + 1).rev().find(|&i| x >= cut(i)).unwrap_or(-2);
    let (a, b) = (cut(i), cut(i + 1));
    let id = (k as i32 * 40 + i.rem_euclid(n) + 1) as u16;
    let (dx, dy) = ((x - a).min(b - x), (y - y0).min(y1 - y));
    let corner = 1.5 + 3. * hash(id as u32 * 7 + (x - a > b - x) as u32 * 2 + (y - y0 > y1 - y) as u32);
    Stone { id, edge: dx.min(dy).min((dx + dy - corner) * 0.7), x: x - (a + b) / 2., y: y - (y0 + y1) / 2. }
}
/// A dressed stone: its own tone and tilt, bevelled, pitted, cracked.
fn dressed(s: Stone, x: f32, y: f32, h: usize, out: f32, mat: Mat, seed: u32) -> Bit {
    let crack = hairline(x, y, h, seed, 0.34) && s.edge > 0.5;
    let pock = noise(x, y, h, 64, h as i32 / 4, seed + 7);
    let pit = if pock > 0.86 { 1. } else { 0. };
    let tilt = (s.x * (s.rnd(1) - 0.5) + s.y * (s.rnd(2) - 0.5)) * 0.06;
    bit(s.id + 1, out + smooth(0.2, 2.6, s.edge) * 2.6 + tilt - if crack { 1.4 } else { pit * 0.9 }, (s.rnd(3) - 0.5) * 1.1 + (noise(x, y, h, 18, h as i32 / 14, seed + 9) - 0.5) * 0.9 + speck(x, y, seed) - if crack { 1.1 } else { pit * 0.5 }, mat)
}
/// Boards along x: `y` runs across them, `n` to the surface.
fn boards(x: f32, y: f32, h: usize, n: i32, out: f32, mat: Mat, seed: u32) -> Bit {
    let wide = h as f32 / n as f32;
    let row = (y / wide).floor();
    let r = (row as i32).rem_euclid(n) as u32 + seed * 31;
    let cuts = [hash(r * 3 + 1) * 60., 80. + hash(r * 3 + 2) * 60., 172. + hash(r * 3 + 3) * 60.].map(f32::round);
    let k = cuts.iter().filter(|c| x >= **c).count() % 3;
    let end = cuts.iter().map(|c| (x - c).abs()).fold(1e9, f32::min);
    let d = y - (row + 0.5) * wide;
    let id = (r * 3 + k as u32) as u16 + 1;
    let own = hash(id as u32 * 7 + seed);
    // Grain that flows round a knot.
    let (kx, ky) = ((x - hash(id as u32 * 5) * 256. + 128.).rem_euclid(256.) - 128., d - (own - 0.5) * wide * 0.5);
    let knot = (kx * 0.45).hypot(ky);
    let flow = d + 2.4 * (-(kx * 0.09).powi(2)).exp() * ky.signum();
    let g = noise(x, (flow + own * 37.).rem_euclid(h as f32), h, 14, h as i32 / 2, seed + 3) - 0.5;
    let nail = rivet(end - 3.5, d.abs() - wide * 0.28, 0.9);
    let edge = (wide / 2. - d.abs()).min(end + 0.2);
    let mut q = bit(id, out + smooth(0., 1.8, edge) * 1.8 + g * 1.1, (own - 0.5) * 1.0 + if g > 0.24 { -0.9 } else if g < -0.3 { 0.4 } else { 0. } + if knot < 1.3 { -1.4 } else if knot < 2.6 { 0.5 } else if knot < 3.4 { -0.8 } else { 0. }, mat);
    if let Some((up, t)) = nail && end > 1.5 { q.high += up * 0.5; q.tone += t * 0.8 - 0.8; }
    q
}
/// A squared beam seen face on: `along` runs down it, `d` across from its middle. Split, chipped, darker at the corners.
fn beam(along: f32, d: f32, half: f32, h: usize, out: f32, seed: u32) -> Bit {
    let g = noise(along, (d + 60.) * 1.0, h, 9, h as i32 / 2, seed) - 0.5;
    let split = (d - 2.5 * (noise(along, 3., h, 12, 1, seed + 1) - 0.5) - 1.).abs() < 0.6 && noise(along, 9., h, 7, 1, seed + 2) > 0.55;
    let chip = 1.6 * smooth(0.6, 0.8, noise(along, d.signum() * 9. + 20., h, 26, 4, seed + 3));
    bit(700 + (seed % 90) as u16, out + face(d, half - chip, 2.4) * 1.2 - if split { 1.5 } else { 0. } + g * 0.7, 0.35 + g * 1.5 - if split { 1.4 } else { 0. }, mat(WOOD).up(1.2))
}
/// Something long and wandering, like a root: signed distance from its middle at `t` along it.
fn wander(x: f32, t: f32, h: usize, at: f32, amp: f32, seed: u32) -> f32 {
    let mid = at + amp * (noise(at, t, h, 1, 5, seed) - 0.5) * 2. + amp * 0.35 * (noise(at, t, h, 1, 17, seed + 1) - 0.5);
    (x - mid + 128.).rem_euclid(256.) - 128.
}
/// A skull face on, `r` pixels to the cheekbones.
fn skull(a: f32, b: f32, r: f32, seed: f32) -> Option<(f32, f32)> {
    let (a, b) = (a / r, b / r);
    let jaw = a.abs() < 0.55 && (0.3..1.18).contains(&b);
    let d = a.hypot(b * if b > 0. { 1.12 } else { 0.98 });
    if d > 1. && !jaw { return None; }
    let eye = ((a.abs() - 0.40) / 0.26).hypot((b - 0.12) / 0.25) < 1.;
    let nose = a.abs() < 0.12 && (0.36..0.62).contains(&b);
    let teeth = (0.80..1.1).contains(&b) && (a * 7. + 20.).fract() < 0.4;
    Some(((1.15 - d * d * 0.8).max(0.2) * r * 0.8 - if eye || nose { r * 0.5 } else { 0. }, if eye || nose { -3. } else if teeth { -1.6 } else { (seed - 0.5) * 0.9 }))
}

// ------------------------------------------------------------------------- the surfaces
type Paint = Box<dyn Fn(f32, f32) -> Bit + Sync>;
const SLATE: Mat = mat(STONE).up(1.5);
const GLOW: Mat = mat(FIRE).up(-1.6).glow(0.3);
/// A crack that was hot once. What is painted here burns nobody, so it must not look like slag, which does.
const DULL: Mat = mat(RUST).up(-1.4).glow(0.08);

fn floor(s: Sprite) -> Paint {
    use Sprite::*;
    let h = 256;
    match s {
        FloorTimber => Box::new(move |x, y| {
            let mut q = boards(x, y, h, 24, 0., mat(WOOD).up(1.35), 1);
            let mud = noise(x, y, h, 6, 6, 41) * 0.7 + noise(x, y, h, 24, 24, 42) * 0.4;
            if mud > 0.74 { q.tone -= 0.8; q.high += 0.4; }
            // Iron straps let into the boards, where the carts ran.
            let (d, _) = rung(y, 128., 53.);
            if d.abs() < 3.5 { let (e, _) = rung(x, 32., 9.); q = bit(890, 1.6 + face(d, 3.5, 1.2) * 0.6, noise(x, y, h, 40, 60, 43) - 0.6, mat(DARK_IRON).up(1.7)); if let Some((u, t)) = rivet(e, d, 1.4) { q.high += u * 0.6; q.tone += t; } }
            q
        }),
        FloorStone => { let q = Slabs::new(h, 16, &[(3, 2), (2, 2), (2, 1), (2, 3), (1, 2), (3, 3), (2, 2), (1, 1)], 11); Box::new(move |x, y| {
            let mut b = dressed(q.stone(x, y), x, y, h, 0., SLATE, 60);
            b.tone += (noise(x, y, h, 7, 7, 3) - 0.5) * 1.0;
            b
        }) }
        FloorMoss => Box::new(move |x, y| {
            let s = cobbles(x, y, h, 14, 12, 0.7, 8);
            let green = noise(x, y, h, 6, 6, 71) * 0.7 + noise(x, y, h, 26, 26, 72) * 0.5;
            if green > 0.80 || s.edge < 2.2 && green > 0.54 { return bit(900, 2.2 + noise(x, y, h, 70, 70, 73) * 2.2, (noise(x, y, h, 60, 60, 74) - 0.5) * 1.8, mat(MOSS).up(1.)); }
            dressed(s, x, y, h, 0., SLATE.up(-0.1), 61)
        }),
        FloorCistern => Box::new(move |x, y| {
            // Tile laid true and then drowned: a star in every fourth square, some gone, a drain here and there.
            let (i, j) = ((x / 16.).floor(), (y / 16.).floor());
            let (u, w) = (x - i * 16. - 8., y - j * 16. - 8.);
            let id = (j * 16. + i + 1.) as u16;
            let r = hash(id as u32 * 17);
            let (cu, cw) = (rung(x, 64., 32.).0, rung(y, 64., 32.).0);
            let (du, dw) = (rung(x, 128., 96.).0, rung(y, 128., 32.).0);
            let drain = du.hypot(dw);
            if drain < 12. {
                if drain > 9.5 { return bit(870, 1.5 + round(drain - 10.8, 1.6), 0.4, mat(GOLD).up(-0.2)); }
                let (b, _) = rung(du, 4., 2.);
                return if b.abs() < 1. { bit(871, 0.5, 0., mat(DARK_IRON).up(1.6)) } else { bit(872, -4., -1.5, mat(BLACK)) };
            }
            let slime = noise(x, y, h, 7, 7, 90) * 0.75 + noise(x, y, h, 30, 30, 91) * 0.35;
            if r > 0.955 { return bit(id, -0.8 + noise(x, y, h, 60, 60, 4), -0.4, SLATE.up(-0.5)); }
            let star = (cu.abs() + cw.abs() - 19.).abs() < 2.6 || cu.abs().max(cw.abs()) < 5.5 && cu.abs() + cw.abs() < 8.5;
            let mut b = bit(id, face(u.abs().max(w.abs()), 8., 1.6) + (u * (r - 0.5) + w * (hash(id as u32) - 0.5)) * 0.06, (hash(id as u32 * 5) - 0.5) * 0.8 + speck(x, y, 7), if star { mat(STONE).up(1.9) } else { mat(TEAL).up(1.0) });
            if slime > 0.66 { b.tone -= 1.; b.high += 0.5; }
            if hairline(x, y, h, 92, 0.3) { b.tone -= 1.1; b.high -= 1.; }
            b
        }),
        FloorEmber => Box::new(move |x, y| {
            let (cx, cy) = (rung(x, 128., 48.).0, rung(y, 128., 80.).0);
            let far = cx.abs().max(cy.abs());
            if far < 16. {
                // A grate over the flues.
                if far > 12.5 { let mut q = bit(860, 1.5 + face(far - 14.2, 1.8, 1.), 0.2, mat(DARK_IRON).up(1.9)); if let Some((u, t)) = rivet(cx.abs() - 14.2, cy.abs() - 14.2, 1.3) { q.high += u; q.tone += t; } return q; }
                let (b, _) = rung(cx, 5., 0.);
                if b.abs() < 1.4 { return bit(861, 0.6 + round(b, 1.4) * 0.5, -0.1, mat(DARK_IRON).up(1.4)); }
                return bit(862, -5., 0.7 - far * 0.10 + noise(x, y, h, 60, 60, 13), GLOW);
            }
            let row = (y / 16.).floor();
            let sx = x + if row.rem_euclid(2.) == 1. { 16. } else { 0. };
            let i = (sx / 32.).floor();
            let (u, w) = (sx - i * 32. - 16., y - row * 16. - 8.);
            let id = (row * 8. + i.rem_euclid(8.) + 1.) as u16;
            hot(bricks(id, (16. - u.abs()).min(8. - w.abs()), x, y, h), x, y, h, 5, 5, 33)
        }),
        FloorBone => Box::new(move |x, y| {
            // Chips of bone set in rings on chips of slate, and a skull let in at the middle of each.
            let s = cobbles(x, y, h, 46, 44, 0.55, 21);
            let (mx, my) = (rung(x - s.x, 128., 64.).0, rung(y - s.y, 128., 64.).0);
            let (r, a) = (mx.hypot(my), my.atan2(mx));
            let (kx, ky) = (rung(x, 128., 64.).0, rung(y, 128., 64.).0);
            if let Some((up, t)) = skull(kx, ky, 11., 0.6) { return bit(850, 1. + up * 0.35, t + 0.2, mat(BONE).up(1.2)); }
            let pale = (r - 50.).abs() < 4. || (r - 18.).abs() < 3.5 || r > 22. && r < 46. && (a * 12. / TAU + 0.5).rem_euclid(1.) < 0.22 || r > 72. && (rung(x - s.x, 16., 0.).0.abs() + rung(y - s.y, 16., 0.).0.abs()) < 5.;
            let gone = noise(x - s.x, y - s.y, h, 9, 9, 22) > 0.78;
            bit(s.id, smooth(0.1, 1.3, s.edge) * 1.6 + (s.x * (s.rnd(4) - 0.5) + s.y * (s.rnd(5) - 0.5)) * 0.2, (s.rnd(1) - 0.5) * 1.0 - if gone { 0.8 } else { 0. }, if pale && !gone { mat(BONE).up(0.9) } else { mat(LINEN).up(0.2) })
        }),
        CeilTimber => Box::new(move |x, y| {
            let ((a, i), (b, _)) = (rung(y, 128., 20.), rung(x, 64., 16.));
            if a.abs() < 10. { let mut q = beam(x, a, 10., h, 13., 11); if let Some((u, t)) = rivet(b.abs() - 3.5, a.abs() - 4., 1.3) { q = bit(880, q.high + u, t, mat(DARK_IRON).up(1.6)); } return q; }
            if b.abs() < 6.5 { return beam(y, b, 6.5, h, 7., 20 + rung(x, 64., 16.).1 as u32); }
            let mut q = boards(x, y, h, 18, 0., mat(WOOD).up(0.7), 4);
            if hash(q.id as u32 * 3 + 9) > 0.93 { q = bit(990, -3., -1., mat(BLACK)); }
            q.tone -= smooth(18., 10., a.abs()) * 0.8 + 0.0 * i as f32;
            q
        }),
        CeilStone => Box::new(move |x, y| {
            // Coffers between ribs, a boss where the ribs cross.
            let (a, b) = (rung(x, 64., 0.).0, rung(y, 64., 0.).0);
            let knob = a.hypot(b);
            if knob < 9. { let petal = (b.atan2(a) * 8. / TAU).rem_euclid(1.); return bit(840, 13. + round(knob, 9.) * 0.5 - if knob > 3. && petal < 0.2 { 1.5 } else { 0. }, 0.5 - if knob > 3. && petal < 0.2 { 1. } else { 0. }, SLATE.up(0.3)); }
            let d = a.abs().min(b.abs());
            if d < 7. { let along = if a.abs() < b.abs() { y } else { x }; let joint = rung(along, 32., 16.).0.abs() < 0.7; return bit(841 + (along / 32.) as u16 % 8, 8. + face(d, 7., 2.) - if d < 1.5 { 1.2 } else { 0. } - if joint { 1.5 } else { 0. }, 0.2 + (noise(x, y, h, 30, 30, 45) - 0.5) * 1.2 - if joint { 1. } else { 0. }, SLATE.up(0.1)); }
            if d < 12. { return bit(842, 4. + face(d - 9.5, 2.5, 1.), -0.1, SLATE); }
            dressed(cobbles(x, y, h, 8, 8, 0.2, 46), x, y, h, 0., SLATE.up(-0.5), 47)
        }),
        CeilMoss => Box::new(move |x, y| {
            for (k, at) in [30., 118., 190.].into_iter().enumerate() { let d = wander(x, y, h, at, 34., 80 + k as u32 * 3); let r = 2.2 + 2. * noise(at, y, h, 1, 9, 84 + k as u32); if d.abs() < r { return bit(910 + k as u16, 5. + round(d, r), (noise(x, y, h, 60, 90, 85) - 0.5) * 1.6 + 0.2, mat(LEATHER).up(0.9)); } }
            let g = noise(x, y, h, 7, 7, 77) + 0.3 * noise(x, y, h, 30, 30, 78);
            if g > 0.78 { return bit(900, 3. + (g - 0.78) * 14. + noise(x, y, h, 70, 70, 79) * 2., (noise(x, y, h, 60, 60, 74) - 0.5) * 1.9, mat(MOSS).up(0.8)); }
            dressed(cobbles(x, y, h, 11, 10, 0.75, 48), x, y, h, 0., SLATE.up(-0.35), 49)
        }),
        CeilCistern => Box::new(move |x, y| {
            let ((a, _), (b, _)) = (rung(x, 128., 0.), rung(y, 64., 0.));
            if a.abs() < 9. { return dressed(Stone { id: (y / 32.) as u16 + 1, edge: (9. - a.abs()).min(rung(y, 32., 16.).0.abs()), x: a, y: 0. }, x, y, h, 10., SLATE.up(0.2), 52); }
            if b.abs() < 5. { return dressed(Stone { id: (x / 32.) as u16 + 20, edge: (5. - b.abs()).min(rung(x, 32., 16.).0.abs()), x: 0., y: b }, x, y, h, 6., SLATE.up(0.1), 53); }
            // A bronze main slung under the tile.
            let p = rung(x, 128., 40.).0;
            if p.abs() < 5. { let f = rung(y, 64., 32.).0.abs() < 3.; return bit(845 + f as u16, 9. + round(p, 5.) + if f { 1.5 } else { 0. }, (noise(x, y, h, 30, 60, 54) - 0.5) * 1.6 - 0.2, if noise(x, y, h, 14, 14, 55) > 0.62 { mat(TEAL).up(1.) } else { mat(GOLD).up(-0.4) }); }
            let (i, j) = ((x / 8.).floor(), (y / 8.).floor());
            let id = (j * 32. + i + 1.) as u16;
            let lime = noise(x, y, h, 12, 12, 56) + 0.35 * (noise(x, y, h, 60, 60, 67) - 0.5);
            bit(id, face((x - i * 8. - 4.).abs().max((y - j * 8. - 4.).abs()), 4., 1.2), (hash(id as u32 * 5) - 0.5) * 0.9 + if lime > 0.72 { 1.2 } else if lime < 0.25 { -0.8 } else { 0. }, if hash(id as u32) > 0.95 { SLATE.up(-1.) } else { mat(TEAL).up(0.5) })
        }),
        CeilEmber => Box::new(move |x, y| {
            let ((a, _), (b, _)) = (rung(x, 64., 0.), rung(y, 128., 0.));
            if b.abs() < 9. { return girder(b, x, 9., 10., h, 57); }
            if a.abs() < 6. { return girder(a, y, 6., 6., h, 58); }
            let (c, d) = (rung(x, 64., 32.).0, rung(y, 64., 32.).0);
            // Slots with the fire on the other side of them.
            if hash2((x / 64.) as i32, (y / 64.) as i32, 9) > 0.55 && c.abs() < 13. && d.abs() < 12. { let (e, _) = rung(d, 8., 0.); return if e.abs() < 1.6 && c.abs() < 11. { bit(863, -4., 0.4 - c.abs() * 0.06, GLOW) } else { bit(864, 1.4 + smooth(1.6, 3., e.abs()), 0.1, mat(DARK_IRON).up(1.6)) }; }
            let soot = noise(x, y, h, 9, 9, 59) - 0.5 + 0.30 * (noise(x, y, h, 48, 48, 66) - 0.5);
            let seam = c.abs() > 25.2 || d.abs() > 30.5;
            bit(865 + (x / 64.) as u16 + (y / 64.) as u16 * 4, if seam { -1. } else { 0.4 }, soot * 1.6 + speck(x, y, 60) - if seam { 0.8 } else { 0. }, if soot > 0.24 { mat(RUST).up(-0.9) } else { mat(DARK_IRON).up(1.4) })
        }),
        _ => Box::new(move |x, y| {
            // The inside of something very large: a spine, and ribs off either side of it.
            let (a, _) = rung(x, 128., 64.);
            let (b, _) = rung(y, 256. / 14., 0.);
            if a.abs() < 9. { let w = 9. - 3.5 * smooth(5., 9., b.abs()); if a.abs() < w { return bit(830 + (y / 18.28) as u16, 9. + round(a, w) * 0.7 - smooth(6., 9., b.abs()) * 4. + if a.abs() < 1.6 { 2. } else { 0. }, (noise(x, y, h, 60, 60, 61) - 0.5) * 1.2, mat(BONE).up(0.9)); } }
            let (r, k) = rung(y + 0.0060 * a * a, 256. / 14., 0.);
            let thick = 4.6 - 0.028 * a.abs() + 0.8 * (hash2(k.rem_euclid(14), (x > 128.) as i32 + 2 * (a > 0.) as i32, 62) - 0.5);
            let broken = hash2(k.rem_euclid(14), (a > 0.) as i32 + 2 * (x / 128.) as i32, 63) > 0.86 && a.abs() > 30.;
            if r.abs() < thick && !broken { return bit(800 + k.rem_euclid(14) as u16, 6. + round(r, thick) - a.abs() * 0.05, (noise(x, y, h, 24, 60, 64) - 0.5) * 1.3 + 0.1, mat(BONE).up(0.6)); }
            let q = noise(x, y, h, 20, 20, 65) - 0.5;
            bit(1, q * 3., q * 1.5 - 0.6 - smooth(8., 3., r.abs()) * 0.5, mat(LINEN).up(-0.9))
        }),
    }
}

fn bricks(id: u16, edge: f32, x: f32, y: f32, h: usize) -> Bit {
    let r = noise(x, y, h, 40, h as i32 / 6, 36) - 0.5;
    bit(id, smooth(0.2, 2., edge) * 2. + r * 1.1, (hash(id as u32 * 23) - 0.5) * 1.3 + r * 0.9 + speck(x, y, 9), mat(DARK_IRON).up(1.75))
}
/// A few long cracks where heat came up, dull by now, and the rust about them.
fn hot(b: Bit, x: f32, y: f32, h: usize, nx: i32, ny: i32, seed: u32) -> Bit {
    let c = cobbles(x, y, h, nx, ny, 0.9, seed);
    let wob = (c.edge + (noise(x, y, h, 34, h as i32 / 8, seed + 1) - 0.5) * 6.).abs();
    let alive = smooth(0.42, 0.62, noise(x, y, h, 6, h as i32 / 42, seed + 2));
    if wob < 1.3 * alive { return bit(950, -2., 0.6 * alive + if wob < 0.6 { 0.6 } else { 0. }, DULL); }
    let near = alive * smooth(6., 1.3, wob);
    Bit { high: b.high - if wob < 2. && alive > 0. { 1.5 } else { 0. }, mat: if near > 0.42 { mat(RUST).up(near * 0.3 - 0.9) } else { b.mat }, ..b }
}
/// An iron girder: flanges down both edges, rivets along them.
fn girder(d: f32, along: f32, half: f32, out: f32, h: usize, seed: u32) -> Bit {
    let lip = d.abs() > half - 3.5;
    let rust = noise(along, d + 50., h, 18, 24, seed) - 0.5 + 0.3 * (noise(along, d + 50., h, 64, 64, seed + 9) - 0.5);
    let mut q = bit(866 + lip as u16, out + if lip { 2. + face(d.abs() - half + 1.8, 1.8, 1.) } else { 0. }, rust * 1.6 - if lip { 0. } else { 0.7 }, if rust > 0.22 { mat(RUST).up(-0.6) } else { mat(DARK_IRON).up(1.9) });
    if !lip && let Some((u, t)) = rivet(rung(along, 12., 6.).0, d.abs() - (half - 6.).max(0.), 1.5) { q.high += u; q.tone += t + 0.5; }
    q
}

/// `z` is measured up from the foot of the wall, which is the bottom row. Corridors end at about 83.
fn wall(s: Sprite) -> Paint {
    use Sprite::*;
    let h = 128;
    // Damp and dirt climb from the floor.
    let grime = move |x: f32, z: f32| -smooth(26., 0., z + 12. * (noise(x, z, h, 26, 6, 12) - 0.5)) * 1.1;
    // Streaks running down from a ledge at height `from`.
    let streak = move |x: f32, z: f32, from: f32, seed: u32| { let n = noise(x, 1., h, 64, 1, seed); let long = 50. * noise(x, 1., h, 23, 1, seed + 1); if n > 0.70 && z < from && z > from - long { -0.9 * smooth(from - long, from, z).max(0.3) } else { 0. } };
    match s {
        WallTimber => Box::new(move |x, y| {
            let z = 128. - y;
            let ((p, bay), dirt) = (rung(x, 64., 12.), grime(x, z));
            let mut q = 'made: {
                // Head beam, posts, sill; iron where they meet.
                if (82. ..98.).contains(&z) { let d = z - 90.; let mut q = beam(x, d, 8., h, 12., 14); if p.abs() < 6. { q = bit(881, q.high + 0.8, (noise(x, y, h, 60, 30, 15) - 0.5) * 1.2, mat(DARK_IRON).up(1.7)); if let Some((u, t)) = rivet(p.abs() - 3., d.abs() - 4., 1.4) { q.high += u; q.tone += t; } } break 'made q; }
                if p.abs() < 7.5 { break 'made beam(y, p, 7.5, h, 8., 30 + bay.rem_euclid(4) as u32); }
                if z < 9. { break 'made dressed(ashlar(x, y, &[119., 128.], 30., 16), x, y, h, 5., SLATE, 17); }
                let bay = ((x - 12.) / 64.).floor().rem_euclid(4.) as i32;
                let u = (x - 12.).rem_euclid(64.) - 32.;
                if bay == 1 || bay == 3 {
                    let d = (u * if bay == 1 { 1. } else { -1. } * 73. / 50. - (z - 45.)) * 0.56;
                    if d.abs() < 5. && z < 82. { break 'made beam(u + z, d, 5., h, 5., 36 + bay as u32); }
                }
                if bay == 3 {
                    // The boards have gone here; what they held back has not.
                    let c = cobbles(x, y, h, 18, 11, 0.8, 18);
                    break 'made if c.rnd(2) > 0.42 { dressed(c, x, y, h, -3., SLATE.up(-0.3), 19) } else { bit(620, -3. + noise(x, y, h, 60, 30, 20) * 2., noise(x, y, h, 50, 25, 21) * 1.6 - 1.2, mat(DRAB).up(0.7)) };
                }
                let b = boards(y * 2., x, 256, 26, 0., mat(WOOD).up(0.95), 22);
                if hash(b.id as u32 * 3 + 5) > 0.95 { break 'made bit(991, -4., -1., mat(BLACK)); }
                b
            };
            q.tone += dirt + streak(x, z, 82., 23) - if (74. ..82.).contains(&z) { 0.7 } else { 0. };
            q
        }),
        WallStone => Box::new(move |x, y| {
            let z = 128. - y;
            let (p, _) = rung(x, 128., 24.);
            let mut q = 'made: {
                // A string course with teeth under it, a chamfered plinth, piers of big blocks.
                let pier = p.abs() < 12.;
                let out = if pier { 7. } else { 0. };
                if (84. ..96.).contains(&z) {
                    if z >= 92. { break 'made bit(810, out + 8. + face(z - 94., 2., 1.), 0.7, SLATE.up(0.4)); }
                    if z >= 90. { break 'made bit(811, out + 4., -0.6, SLATE); }
                    let (t, k) = rung(x, 8., 0.);
                    break 'made if t.abs() < 2.8 && hash(k as u32) > 0.08 { bit(812 + k as u16, out + 5. + face(t, 2.8, 1.), 0.2 + (hash(k as u32 + 3) - 0.5) * 0.8, SLATE.up(0.2)) } else { bit(813, out + 1., -1.3, SLATE) };
                }
                if pier {
                    let s = Stone { id: 300 + (z / 16.) as u16, edge: (12. - p.abs()).min(rung(z, 16., 4.).0.abs()), x: p, y: 0. };
                    if (30. ..76.).contains(&z) && p.abs() < 5.5 { break 'made bit(320, 5. - face(p, 5.5, 2.) * 0.4, -0.7 + (noise(x, y, h, 50, 30, 24) - 0.5), SLATE.up(-0.2)); }
                    break 'made dressed(s, x, y, h, out, SLATE.up(0.25), 25);
                }
                if z < 16. { let e = rung(x, 32., 5.).0.abs(); break 'made bit(330 + (x / 32.) as u16, 4. - smooth(12., 16., z) * 4. - if e < 0.8 { 1.5 } else { 0. }, (noise(x, y, h, 40, 20, 26) - 0.5) * 1.2 + if z > 12. { 0.6 } else { 0. } - if e < 0.8 { 1. } else { 0. }, SLATE.up(0.1)); }
                dressed(ashlar(x, y, &[0., 16., 32., 48., 64., 80., 96., 112.], 30., 3), x, y, h, 0., SLATE, 27)
            };
            q.tone += grime(x, z) + streak(x, z, 84., 28);
            q
        }),
        WallMoss => Box::new(move |x, y| {
            let z = 128. - y;
            for (k, at) in [50., 150., 215.].into_iter().enumerate() { let d = wander(x, y, h, at, 18., 100 + k as u32 * 5); let r = 1.4 + 2.2 * noise(at, y, h, 1, 7, 103 + k as u32); if d.abs() < r { return bit(910 + k as u16, 7. + round(d, r) * 1.2, (noise(x, y, h, 60, 50, 85) - 0.5) * 1.8 + 0.3 + grime(x, z) * 0.5, mat(WOOD).up(0.5)); } }
            // Moss lies along the tops of things and hangs in rags off the band.
            let hang = 34. * noise(x, 0., h, 52, 1, 107).powi(2) * smooth(0.35, 0.75, noise(x, 0., h, 9, 1, 108));
            let foot = 5. + 14. * noise(x, 0., h, 30, 1, 109) * noise(x, 0., h, 7, 1, 110);
            if z < foot || z < 92. && z > 90. - hang { return bit(900, 6. + noise(x, y, h, 70, 35, 111) * 3., (noise(x, y, h, 64, 32, 112) - 0.5) * 2. + if z > 88. { 0.8 } else if z > foot && z < 91.5 - hang { -1.1 } else { 0. }, mat(MOSS).up(1.2)); }
            let mut q = if (84. ..98.).contains(&z) { dressed(ashlar(x, y, &[30., 44.], 36., 113), x, y, h, 5., SLATE.up(0.2), 114) } else {
                let c = cobbles(x, y, h, 11, 6, 0.75, 22);
                if c.edge < 1.8 && noise(x, y, h, 10, 5, 115) > 0.5 { return bit(900, 1.8 + noise(x, y, h, 70, 35, 111) * 1.5, (noise(x, y, h, 64, 32, 112) - 0.5) * 1.6, mat(MOSS).up(0.8)); }
                dressed(c, x, y, h, 0., SLATE, 116)
            };
            q.tone += grime(x, z) + streak(x, z, 84., 117);
            q
        }),
        WallCistern => Box::new(move |x, y| {
            let z = 128. - y;
            let (p, _) = rung(x, 128., 88.);
            let water = 22. + 2. * (noise(x, 0., h, 16, 1, 120) - 0.5);
            let mut q = 'made: {
                if p.abs() < 11. { break 'made dressed(Stone { id: 340 + (z / 21.33) as u16, edge: (11. - p.abs()).min(rung(z, 21.333, 0.).0.abs()), x: p, y: 0. }, x, y, h, 6., SLATE.up(0.35), 121); }
                // The main, on brackets.
                let d = z - 104.;
                let (f, _) = rung(x, 64., 24.);
                if d.abs() < 6.5 && (f.abs() < 3. || d.abs() < 5.) { let old = noise(x, y, h, 18, 9, 122) > 0.6; break 'made bit(846 + (f.abs() < 3.) as u16, 8. + round(d, if f.abs() < 3. { 6.5 } else { 5. }), (noise(x, y, h, 40, 40, 123) - 0.5) * 1.5 - 0.1, if old { mat(TEAL).up(1.4) } else { mat(GOLD).up(-0.3) }); }
                if (76. ..92.).contains(&z) {
                    // A running wave in stone and gilt.
                    let (u, w) = (rung(x, 16., 8.).0, z - 84.);
                    if w.abs() > 6. { break 'made bit(815, 3.5 + face(w.abs() - 7., 1.2, 0.8), 0.5, SLATE.up(0.5)); }
                    let r = u.hypot(w);
                    let curl = (r - 4.2 - 0.5 * w.atan2(u)).abs() < 1.1 || w < -3.6 && w > -5.4;
                    break 'made if curl { bit(816, 2.6, 0.3, mat(GOLD).up(0.3)) } else { bit(817, 0.8, -0.2, mat(BLUE).up(0.7)) };
                }
                let row = (y / 8.).floor();
                let sx = x + 4. * row.rem_euclid(2.);
                let i = (sx / 16.).floor();
                let id = (row * 16. + i.rem_euclid(16.) + 1.) as u16;
                if hash(id as u32 * 31) > 0.955 { break 'made bit(1000, -1.5 + noise(x, y, h, 70, 35, 124) * 1.4, -0.2, SLATE.up(-0.5)); }
                bit(id, face((sx - i * 16. - 8.).abs() - 4., 4., 1.3).min(face(y - row * 8. - 4., 4., 1.3)) * 1.2, (hash(id as u32 * 11) - 0.5) * 1.1 + speck(x, y, 125), mat(TEAL).up(1.35))
            };
            let run = noise(x, 1., h, 50, 1, 126);
            q.tone += if run > 0.76 && z < 98. && z > 98. - 90. * noise(x, 1., h, 19, 1, 127) { 0.9 } else { 0. } + streak(x, z, 76., 128);
            if z < water { q.tone -= 1.2; if noise(x, y, h, 40, 20, 129) > 0.6 { q.mat = mat(MOSS).up(1.); } } else if z < water + 2. { q.tone += 1.; }
            q
        }),
        WallEmber => Box::new(move |x, y| {
            let z = 128. - y;
            let (p, _) = rung(x, 64., 0.);
            let mut q = 'made: {
                if (84. ..100.).contains(&z) { break 'made girder(z - 92., x, 8., 9., h, 130); }
                if p.abs() < 7. { break 'made girder(p, y, 7., 6., h, 131); }
                let (bay, u) = ((x / 64.).floor() as i32, x.rem_euclid(64.) - 32.);
                if z < 10. { break 'made bit(870 + bay as u16, 3. + face(z - 5., 5., 1.5), (noise(x, y, h, 40, 20, 132) - 0.5) * 1.4, mat(DARK_IRON).up(1.6)); }
                if bay == 1 {
                    // A stoke-hole: teeth in an iron mouth.
                    let (a, b) = (u.abs() / 18., (z - 44.) / 20.);
                    let r = (a.powi(4) + b.powi(4)).powf(0.25);
                    if r < 1.25 {
                        if r > 1. { let mut q = bit(871, 5. + face(r - 1.12, 0.13, 0.05) * 20., 0.2, mat(DARK_IRON).up(1.9)); if let Some((v, t)) = rivet(rung(x, 9., 0.5).0, rung(z, 9., 44.).0, 1.) { q.high += v * 0.5; q.tone += t * 0.6; } break 'made q; }
                        let (t, _) = rung(u, 7., 0.);
                        let tooth = 3.4 - ((z - 44.).abs() * -0.16 + 3.2).max(0.);
                        break 'made if t.abs() < tooth { bit(872, 3., -0.3, mat(DARK_IRON).up(1.3)) } else { bit(873, -5., 1.5 - r * 1.3 - (z - 30.) * 0.03 + noise(x, y, h, 60, 30, 133), GLOW) };
                    }
                }
                if bay == 3 {
                    let (cx, cz) = (rung(u, 48., 24.).0, rung(z, 34., 14.).0);
                    let edge = (u.abs() - 24.).abs().min(cz.abs());
                    let mut q = bit(874 + ((z - 14.) / 34.) as u16, 2. - if edge < 0.8 { 2. } else { 0. }, (noise(x, y, h, 18, 9, 134) - 0.5) * 1.7 - if edge < 0.8 { 1. } else { 0. }, if noise(x, y, h, 14, 7, 135) > 0.66 { mat(RUST).up(-0.9) } else { mat(DARK_IRON).up(1.5) });
                    if let Some((v, t)) = rivet(cx.abs() - 3.5, cz.abs() - 4., 1.5).or(rivet(rung(u, 12., 6.).0, cz.abs() - 4., 1.5)) { q.high += v; q.tone += t; }
                    break 'made q;
                }
                let row = (y / 8.).floor();
                let sx = x + 8. * row.rem_euclid(2.);
                let i = (sx / 16.).floor();
                hot(bricks((row * 16. + i.rem_euclid(16.) + 1.) as u16, (8. - (sx - i * 16. - 8.).abs()).min(4. - (y - row * 8. - 4.).abs()), x, y, h), x, y, h, 5, 3, 37)
            };
            if q.mat.glow == 0. { q.tone += grime(x, z) + streak(x, z, 84., 136); }
            q
        }),
        _ => Box::new(move |x, y| {
            let z = 128. - y;
            let pale = mat(LINEN).up(0.75);
            let bay = (x / 64.).floor();
            let u = x - bay * 64. - 32.;
            let mut q = 'made: {
                if (86. ..102.).contains(&z) {
                    // Shin-bones laid side by side between two mouldings.
                    let w = z - 94.;
                    if w.abs() > 6. { break 'made bit(820, 7. + face(w.abs() - 7., 1.2, 0.8), 0.5, pale.up(0.4)); }
                    let (t, k) = rung(x, 6.4, 3.2);
                    let r = 1.7 + 0.9 * smooth(3., 5., w.abs());
                    break 'made if t.abs() < r { bit(821 + k as u16, 3. + round(t, r), (hash(k as u32) - 0.5) * 1.2, mat(BONE).up(1.1)) } else { bit(819, 0., -1.5, mat(LINEN).up(-0.8)) };
                }
                // Arched niches, racked with the dead.
                let top = 60. + 18. * (1. - (u / 23.).powi(2)).max(0.).sqrt();
                let inside = (23. - u.abs()).min(z - 14.).min((top - z) * 0.8);
                if inside > 0. {
                    if z > 38. {
                        let (row, c) = (((z - 38.) / 13.).floor(), (z - 38.).rem_euclid(13.) - 6.);
                        let (a, k) = rung(u + 5.75 * (row as i32 % 2) as f32, 11.5, 0.);
                        let seed = hash2(k + bay as i32 * 9, row as i32, 44);
                        if seed > 0.08 && let Some((up, t)) = skull(a + (seed - 0.5) * 2., 0.5 - c, 5.3, seed) { break 'made bit(500 + (k + 4) as u16 + row as u16 * 9 + bay as u16 * 40, -2. + up, t, mat(BONE).up(1.15)); }
                    } else if z > 36. { break 'made bit(822, 1., 0.5, pale.up(-0.2)); } else {
                        // Thigh-bones stacked ends out.
                        let row = ((z - 14.) / 5.5).floor();
                        let (a, k) = rung(u + 2.9 * (row as i32 % 2) as f32, 5.8, 0.);
                        let c = (z - 14.) - (row + 0.5) * 5.5;
                        let (d, seed) = (a.hypot(c), hash2(k + bay as i32 * 13, row as i32, 45));
                        if d < 2.9 && seed > 0.06 { break 'made bit(700 + (k + 5) as u16 + row as u16 * 12 + bay as u16 * 60, -3. + round(d, 2.9), (seed - 0.5) * 1.5 - if d < 1.1 { 1.6 } else { 0. }, mat(BONE).up(0.95)); }
                    }
                    break 'made bit(600, -6., -1.6, mat(LINEN).up(-0.9));
                }
                if inside > -5. { let vou = (rung((z - 60.).atan2(u) * 24., 9.5, 0.).0.abs() < 0.7 && z > 60.) || (z <= 60. && rung(z, 12., 0.).0.abs() < 0.7); break 'made bit(823, 4. + face(inside + 2.5, 2.5, 1.2) - if vou { 1.4 } else { 0. }, 0.4 - if vou { 1.1 } else { 0. }, pale.up(0.2)); }
                dressed(ashlar(x, y, &[0., 26., 42., 58., 74., 90., 114., 128.], 32., 9), x, y, h, 1., pale, 46)
            };
            q.tone += grime(x, z) + streak(x, z, 86., 47);
            q
        }),
    }
}

pub fn build(s: Sprite) -> Frame {
    let standing = (Sprite::WallTimber as u16..=Sprite::WallBone as u16).contains(&(s as u16));
    let h = if standing { 128usize } else { 256 };
    let paint = if standing { wall(s) } else { floor(s) };
    let bits: Vec<Bit> = (0..W * h).map(|i| paint((i % W) as f32 + 0.5, (i / W) as f32 + 0.5)).collect();
    let at = |x: i32, y: i32| &bits[y.rem_euclid(h as i32) as usize * W + x.rem_euclid(W as i32) as usize];
    let mut grid: Vec<Option<Px>> = (0..W * h).map(|i| {
        let (x, y) = ((i % W) as i32, (i / W) as i32);
        let b = at(x, y);
        let high = |a: i32, c: i32| at(x + a, y + c).high.clamp(b.high - 4., b.high + 4.);
        // A slope counts twice where it is one pixel wide, or no joint would catch the light.
        let (sx, sy) = ((high(-1, 0) - high(1, 0)) * 0.42, (high(0, 1) - high(0, -1)) * 0.42);
        let n = v(sx, sy, 1.).norm();
        // How much higher everything round about stands: what lies deep is dark.
        let sunk: f32 = [(-2, 0), (2, 0), (0, -2), (0, 2), (-4, -4), (4, -4), (-4, 4), (4, 4), (0, -7)].iter().map(|&(a, c)| (at(x + a, y + c).high - b.high).clamp(-1., 7.)).sum::<f32>() / 9.;
        let lip = n.0 * -0.45 + n.1 * 0.75;
        let val = b.tone + b.mat.bias + 1.55 + if b.mat.glow > 0. { 0. } else { lip * 1.35 - sunk * 0.42 + b.high.min(12.) * 0.02 };
        let top = b.mat.ramp.len() as i32 * 2 - 2;
        Some(Px { part: b.id, mat: b.mat, step: ((val * 2.).round() as i32).clamp(0, top), fine: true, n, out: b.high / 32., near: 0., rgb: None })
    }).collect();
    tidy(&mut grid, W);
    finish(&grid, W, h, 0, 0, false)
}
