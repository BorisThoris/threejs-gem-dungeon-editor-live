//! Which lights are worth asking, and over how much of the picture. Every flame is asked from each pixel in its box whether it can
//! be seen from there, which is a walk through the floor plan and most of what a weak card has to do. A box is what a ball
//! covers, walls or no walls; here it is cut down to the tiles that the light can get to and the eye can see. Nothing that is
//! left out would have been lit, so the picture is the same.

use crate::camera::{Camera, FAR, NEAR};
use crate::level::{Level, MAP};
use crate::scene::Glow;
use gem_core::World;

/// A box on the picture, as `Camera::cover` gives it.
type Span = [f32; 4];
const ALL: Span = [-1., -1., 1., 1.];
const NONE: Span = [1., 1., -1., -1.];
fn both(a: Span, b: Span) -> Span { [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] }

#[derive(Default)]
pub struct Lamps { /// Tile by tile: where it and all within two of it are on the picture, `NONE` when they are out of sight.
    at: Vec<Span>, /// What the eye has been found to see, and the tiles in it.
    seen: Vec<bool>, tiles: Vec<usize>, /// Which light was last in a tile, and the tiles it has yet to go on from.
    been: Vec<u32>, next: Vec<(i32, i32)>, turn: u32,
}

impl Lamps {
    /// Cuts every light's box down to what it may light of what is in sight, and drops those with nothing.
    pub fn trim(&mut self, glows: &mut Vec<Glow>, level: &Level, cam: &Camera, world: Option<&World>) {
        let inside = |x: i32, y: i32| x >= 0 && y >= 0 && x < level.w.min(MAP as i32) && y < level.h.min(MAP as i32);
        let id = |x: i32, y: i32| y as usize * MAP + x as usize;
        let solid = |x: i32, y: i32| !inside(x, y) || level.texels[id(x, y)][0] > 127;
        // A shut door. Its opening ends at the ground; what little creeps under it falls right behind it.
        let shut = |x: i32, y: i32| level.texels[id(x, y)][2] as f32 * 8. / 255. < level.ground[(y * level.w + x) as usize] + 0.03;
        if level.texels.is_empty() || !inside(cam.eye[0].floor() as i32, cam.eye[1].floor() as i32) { return; }

        self.at.resize(MAP * MAP, NONE);
        self.been.resize(MAP * MAP, 0);
        self.seen.clear();
        self.seen.resize(MAP * MAP, false);
        let round = |i: usize| { let (x, y) = ((i % MAP) as i32, (i / MAP) as i32); (-2..=2).flat_map(move |b| (-2..=2).map(move |a| (x + a, y + b))).filter(move |t| inside(t.0, t.1)).map(|(x, y)| y as usize * MAP + x as usize) };
        for i in self.tiles.drain(..) { for j in round(i) { self.at[j] = NONE; } }
        // Doors that have been hit may have holes in them, for the eye.
        let holed: Vec<(i32, i32)> = world.map_or(vec![], |w| w.building.leaves.iter().flat_map(|l| w.floor.doors[l.door].tiles()).collect());
        let (seen, tiles) = (&mut self.seen, &mut self.tiles);
        sight((cam.eye[0], cam.eye[1]), FAR as i32 + 1, |x, y| {
            // And whatever stands beside it, for things stick out of the tiles they are in.
            for (a, b) in (-1..=1).flat_map(|b| (-1..=1).map(move |a| (x + a, y + b))) { if inside(a, b) && !std::mem::replace(&mut seen[id(a, b)], true) { tiles.push(id(a, b)); } }
            !solid(x, y) && (!shut(x, y) || holed.contains(&(x, y)))
        });
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in &self.tiles { let t = level.texels[*i]; if t[0] < 128 { lo = lo.min(level.ground[i / MAP * level.w as usize + i % MAP] - 0.3); hi = hi.max(t[2] as f32 * 8. / 255. + 0.1); } }
        // Light falls on the faces round an open tile, and the shader lets it out of walls from a little within.
        for i in &self.tiles {
            let on = span(cam, ((i % MAP) as f32, (i / MAP) as f32), (lo, hi));
            if on[0] < on[2] { for j in round(*i) { self.at[j] = both(self.at[j], on); } }
        }

        let (at, been, next, turn) = (&self.at, &mut self.been, &mut self.next, &mut self.turn);
        glows.retain_mut(|g| {
            let ([x, y, _, r], size) = (g.at, g.color[3].abs());
            *turn = turn.wrapping_add(1);
            next.clear();
            // The flame is as wide as it is, and may lean over into the next tile.
            for (a, b) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] { next.push(((x + a * size).floor() as i32, (y + b * size).floor() as i32)); }
            let mut on = NONE;
            while let Some((tx, ty)) = next.pop() {
                let near = (x.clamp(tx as f32, tx as f32 + 1.) - x).hypot(y.clamp(ty as f32, ty as f32 + 1.) - y);
                if !inside(tx, ty) || near > r + 0.1 || std::mem::replace(&mut been[id(tx, ty)], *turn) == *turn { continue; }
                on = both(on, at[id(tx, ty)]);
                if !solid(tx, ty) && !shut(tx, ty) || near == 0. { next.extend([(tx + 1, ty), (tx - 1, ty), (tx, ty + 1), (tx, ty - 1)]); }
            }
            let c = g.cover;
            g.cover = [c[0].max(on[0]), c[1].max(on[1]), c[2].min(on[2]), c[3].min(on[3])];
            g.cover[0] < g.cover[2] && g.cover[1] < g.cover[3]
        });
    }
}

/// What a tile covers of the picture, from `lo` to `hi`.
fn span(cam: &Camera, (x, y): (f32, f32), (lo, hi): (f32, f32)) -> Span {
    let at: [[f32; 3]; 8] = std::array::from_fn(|i| cam.local([x + (i & 1) as f32, y + (i >> 1 & 1) as f32, if i > 3 { hi } else { lo }]));
    let (tx, ty) = cam.tan;
    let past = |f: &dyn Fn(&[f32; 3]) -> bool| at.iter().all(f);
    if past(&|p| p[2] < NEAR) || past(&|p| p[0] > p[2] * tx) || past(&|p| p[0] < -p[2] * tx) || past(&|p| p[1] > p[2] * ty) || past(&|p| p[1] < -p[2] * ty) { return NONE; }
    if at.iter().any(|p| p[2] < NEAR) { return ALL; }
    let s = at.iter().fold(NONE, |s, p| { let (u, v) = (p[0] / p[2] / tx, p[1] / p[2] / ty); both(s, [u, v, u, v]) });
    // A little over, for rounding.
    [(s[0] - 0.004).max(-1.), (s[1] - 0.004).max(-1.), (s[2] + 0.004).min(1.), (s[3] + 0.004).min(1.)]
}

/// Calls `open` once or more for every tile that a straight line from the eye can get to, at most `far` away; it answers whether
/// lines go on through that one. For each tile it is kept between which two directions they come in, taken together from both
/// sides: at the worst a tile too many, never one too few.
fn sight((ex, ey): (f32, f32), far: i32, mut open: impl FnMut(i32, i32) -> bool) {
    let (cx, cy) = (ex.floor() as i32, ey.floor() as i32);
    let n = far as usize + 1;
    for (sx, sy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
        // From the eye to the first line across, either way; a direction is y / (x + y), 0 along one and 1 along the other.
        let (ox, oy) = (if sx > 0 { cx as f32 + 1. - ex } else { ex - cx as f32 }, if sy > 0 { cy as f32 + 1. - ey } else { ey - cy as f32 });
        let way = |x: f32, y: f32| if x + y > 0. { y / (x + y) } else { 0.5 };
        const SHUT: (f32, f32) = (2., -1.);
        let (mut row, mut up) = (vec![SHUT; n + 1], vec![SHUT; n + 1]);
        row[0] = (0., 1.);
        for j in 0..n {
            let (y0, y1) = ((oy + j as f32 - 1.).max(0.), oy + j as f32);
            up.fill(SHUT);
            let mut any = false;
            for i in 0..n {
                let (lo, hi) = row[i];
                if lo > hi || !open(cx + sx * i as i32, cy + sy * j as i32) && i + j > 0 { continue; }
                any = true;
                let (x0, x1) = ((ox + i as f32 - 1.).max(0.), ox + i as f32);
                let give = |to: &mut (f32, f32), a: f32, b: f32| { let (a, b) = (lo.max(a - 1e-4), hi.min(b + 1e-4)); if a <= b { *to = (to.0.min(a), to.1.max(b)); } };
                give(&mut row[i + 1], way(x1, y0), way(x1, y1));
                give(&mut up[i], way(x1, y1), way(x0, y1));
            }
            if !any { break; }
            std::mem::swap(&mut row, &mut up);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_core::map::{Floor, Options};

    /// The shader's own question (`reach` in common.wgsl), as far as walls go: a walk from tile to tile.
    fn clear(l: &Level, a: (f32, f32), b: (f32, f32)) -> bool {
        let n = ((b.0 - a.0).hypot(b.1 - a.1) * 64.) as i32 + 1;
        (0..=n).all(|k| { let u = k as f32 / n as f32; let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u); let t = l.texels[y as usize * MAP + x as usize]; t[0] < 128 && t[2] as f32 * 8. / 255. > l.ground[(y as i32 * l.w + x as i32) as usize] + 0.03 })
    }

    /// Whatever is lit and in sight is still in the light's box; and the boxes are smaller, or none of this is worth its while.
    #[test]
    fn nothing_lit_in_sight_is_left_out() {
        let mut seed = 77u32;
        let mut unit = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed >> 8) as f32 / 16_777_216. };
        let (mut lamps, mut held, mut before, mut after) = (Lamps::default(), 0, 0., 0.);
        for k in 0..6 {
            let mut f = Floor::generate(k, 2, Options::default());
            for (i, d) in f.doors.iter_mut().enumerate() { d.open = [0., 1., 0.3][i % 3]; }
            let mut level = Level::default();
            level.build(&f);
            level.update(&f);
            let open: Vec<usize> = (0..f.tiles.len()).filter(|i| f.tiles[*i].open()).collect();
            let any = |unit: &mut dyn FnMut() -> f32| { let i = open[(unit() * open.len() as f32) as usize]; ((i as i32 % f.w) as f32 + 0.05 + 0.9 * unit(), (i as i32 / f.w) as f32 + 0.05 + 0.9 * unit()) };
            for _ in 0..200 {
                let eye = any(&mut unit);
                let mut cam = Camera::default();
                cam.eye = [eye.0, eye.1, level.ground_at(eye.0, eye.1) + 1.4];
                let (s, c) = (unit() * 6.28).sin_cos();
                (cam.fwd, cam.right, cam.up) = ([c, s, 0.], [-s, c, 0.], [0., 0., 1.]);
                cam.lens(90., 640, 360);
                let at = (0..24).map(|_| any(&mut unit)).filter(|p| (p.0 - eye.0).hypot(p.1 - eye.1) < 24.).collect::<Vec<_>>();
                let mut glows: Vec<Glow> = at.iter().enumerate().filter_map(|(i, p)| { let at = [p.0, p.1, level.ground_at(p.0, p.1) + 1.5]; cam.cover(at, 8.).map(|cover| Glow { at: [at[0], at[1], at[2], 8.], color: [i as f32, 0., 0., 0.1], cover }) }).collect();
                let area = |g: &Vec<Glow>| g.iter().map(|g| (g.cover[2] - g.cover[0]) * (g.cover[3] - g.cover[1])).sum::<f32>();
                let all: Vec<f32> = glows.iter().map(|g| g.color[0]).collect();
                before += area(&glows);
                lamps.trim(&mut glows, &level, &cam, None);
                after += area(&glows);
                for _ in 0..80 {
                    let p = any(&mut unit);
                    let spot = [p.0, p.1, level.ground_at(p.0, p.1) + unit() * 2.];
                    let Some((u, v)) = cam.project(spot).filter(|q| q.0.abs() < 1. && q.1.abs() < 1.) else { continue };
                    if !clear(&level, p, eye) { continue; }
                    for i in &all {
                        let l = at[*i as usize];
                        if (l.0 - p.0).hypot(l.1 - p.1) > 7.5 || !clear(&level, p, l) { continue; }
                        held += 1;
                        assert!(glows.iter().any(|g| g.color[0] == *i && g.cover[0] <= u && u <= g.cover[2] && g.cover[1] <= v && v <= g.cover[3]), "floor {k}: from {eye:?} the light at {l:?} is gone from {spot:?}");
                    }
                }
            }
        }
        println!("{held} lit spots held to it; {:.0} % of the boxes left", after / before * 100.);
        assert!(held > 1000 && after < before * 0.85, "{held} spots, {after} of {before}");
    }
}
