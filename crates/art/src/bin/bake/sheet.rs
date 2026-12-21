//! Contact sheets to judge the art by eye: see `main`.

use crate::{make, pack::png, raster::Frame};
use gem_art::Sprite;
use std::path::Path;

pub struct Canvas { pub w: usize, pub h: usize, pub px: Vec<[u8; 4]> }
impl Canvas {
    pub fn new(w: usize, h: usize, c: [u8; 3]) -> Canvas { Canvas { w, h, px: vec![[c[0], c[1], c[2], 255]; w * h] } }
    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, c: [u8; 3]) { for j in y..(y + h).min(self.h) { for i in x..(x + w).min(self.w) { self.px[j * self.w + i] = [c[0], c[1], c[2], 255]; } } }
    /// Anchor at (x, y). `lamp` = where a warm lamp hangs, in units from the anchor.
    pub fn draw(&mut self, f: &Frame, x: i32, y: i32, lamp: Option<[f32; 3]>) {
        for i in 0..f.w * f.h {
            if f.color[i][3] == 0 { continue; }
            let (c, r) = ((i % f.w) as i32, (i / f.w) as i32);
            let (px, py) = (x + c - f.ax, y + r - f.ay);
            if px < 0 || py < 0 || px >= self.w as i32 || py >= self.h as i32 { continue; }
            let rgb = match lamp { None => f.color[i], Some(l) => lit(f.color[i], f.aux[i], (c - f.ax) as f32 + 0.5, (r - f.ay) as f32 + 0.5, &[(l, [1.5, 1.05, 0.62], 4.)]) };
            self.px[py as usize * self.w + px as usize] = [rgb[0], rgb[1], rgb[2], 255];
        }
    }
    pub fn save(&self, path: &Path, k: usize) {
        let (w, h) = (self.w * k, self.h * k);
        let mut out = Vec::with_capacity(w * h * 4);
        for y in 0..h { for x in 0..w { out.extend(self.px[y / k * self.w + x / k]); } }
        std::fs::write(path, png(w, h, &out)).unwrap();
    }
}

pub type Lamp = ([f32; 3], [f32; 3], f32);
/// What the game's light will roughly do to a pixel. (x, y) is its place on screen relative to where the lamps are
/// measured from; lamps are given right, up, out.
pub fn lit(c: [u8; 4], a: [u8; 4], x: f32, y: f32, lamps: &[Lamp]) -> [u8; 4] {
    let (nx, up) = (a[0] as f32 / 127.5 - 1., a[1] as f32 / 127.5 - 1.);
    let n = [nx, up, (1. - nx * nx - up * up).max(0.).sqrt()];
    let p = [x / gem_art::PPU, -y / gem_art::PPU, (a[2] as f32 - 128.) / 32.];
    let mut sum = [0.13, 0.15, 0.24];
    for (at, rgb, reach) in lamps {
        let l = [at[0] - p[0], at[1] - p[1], at[2] - p[2]];
        let len = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt().max(0.05);
        let face = ((n[0] * l[0] + n[1] * l[1] + n[2] * l[2]) / len * 0.8 + 0.2).max(0.);
        let k = face * (1. - len / reach).max(0.).powi(2) * 2.;
        for i in 0..3 { sum[i] += rgb[i] * k; }
    }
    let g = a[3] as f32 / 255.;
    let f = |i: usize| (c[i] as f32 * (sum[i] * (1. - g) + g * 1.1)).min(255.) as u8;
    [f(0), f(1), f(2), 255]
}

const DARK: [u8; 3] = [24, 22, 32];
const MID: [u8; 3] = [92, 86, 88];

/// Turnaround on dark, mid and lit grounds, then every animation in a strip.
pub fn sheet(dir: &Path, s: Sprite) {
    let spec = s.spec();
    let sets: Vec<Vec<Vec<Frame>>> = spec.anims.iter().enumerate().map(|(a, an)| crate::parallel(an.frames as usize, |f| make(s, a, f))).collect();
    // One strip per animation (and per shown direction); the strips flow across the sheet.
    let mut strips: Vec<(Vec<&Frame>, u8)> = vec![];
    if spec.dirs > 1 { for k in [0, 2] { strips.push(((0..8).map(|d| &sets[0][0][d]).collect(), k)); } }
    for set in &sets { for &d in if spec.dirs > 1 { &[1usize, 3, 6][..] } else { &[0][..] } { strips.push((set.iter().map(|f| &f[d]).collect(), u8::from(d == 6))); } }
    if spec.dirs == 1 { strips.push((sets.iter().flatten().map(|f| &f[0]).collect(), 2)); }
    let wide = 640i32;
    let (mut spots, mut x, mut y, mut tall) = (vec![], 0, 0, 0);
    for (row, k) in &strips {
        let most = |f: &dyn Fn(&Frame) -> i32| row.iter().map(|q| f(q)).max().unwrap() + 1;
        let (l, u) = (most(&|f| f.ax), most(&|f| f.ay));
        let (cw, ch) = (l + most(&|f| f.w as i32 - f.ax), u + most(&|f| f.h as i32 - f.ay));
        if x > 0 && x + cw * row.len() as i32 > wide { x = 0; y += tall; tall = 0; }
        for (i, f) in row.iter().enumerate() { spots.push((*f, x + i as i32 * cw, y, cw, ch, l, u, *k)); }
        x += cw * row.len() as i32 + 3;
        tall = tall.max(ch + 2);
    }
    let width = spots.iter().map(|s| s.1 + s.3).max().unwrap();
    let mut c = Canvas::new(width as usize, (y + tall) as usize, DARK);
    for (f, x, y, cw, ch, l, u, k) in spots {
        if k == 1 { c.fill(x as usize, y as usize, cw as usize, ch as usize, MID); }
        c.draw(f, x + l, y + u, (k == 2).then_some([0.9, 1.7, 1.1]));
    }
    c.save(&dir.join(format!("{}.png", spec.name)), (1900 / c.w.max(c.h)).clamp(1, 6));
}

/// Many one-frame things on one sheet, raw above lit.
pub fn board(dir: &Path, name: &str, list: &[Sprite]) {
    let frames: Vec<Vec<Frame>> = crate::parallel(list.len(), |i| {
        let spec = list[i].spec();
        spec.anims.iter().enumerate().flat_map(|(a, an)| (0..if an.frames > 3 { 2 } else { an.frames as usize }).map(move |f| (a, f))).take(10).map(|(a, f)| make(list[i], a, f).swap_remove(0)).collect()
    });
    let (mut x, mut y, mut tall, mut spots) = (4i32, 4i32, 0i32, vec![]);
    for f in frames.iter().flatten() {
        if x + f.w as i32 > 460 { x = 4; y += tall + 4; tall = 0; }
        spots.push((f, x, y));
        x += f.w as i32 + 5;
        tall = tall.max(f.h as i32);
    }
    let h = (y + tall + 4) as usize;
    let mut c = Canvas::new(464, h * 2, DARK);
    c.fill(0, 0, 464, h, [62, 57, 64]);
    for (f, x, y) in spots { for k in 0..2 { c.draw(f, x + f.ax, y + f.ay + k * h as i32, (k == 1).then_some([0.7, 1.2, 1.2])); } }
    c.save(&dir.join(format!("{name}.png")), 4.min(1900 / c.h).max(1));
}

/// One figure per row: every direction flat and lit, then one animation from two sides.
pub fn lineup(dir: &Path, name: &str, anim: &str, list: &[Sprite]) {
    let rows: Vec<Vec<(Frame, bool)>> = crate::parallel(list.len(), |i| {
        let s = list[i];
        // `turn` or `turn:walk` shows only the turnaround, of that animation's second frame.
        let (only, name) = anim.split_once(':').map_or((anim, anim), |(a, b)| (a, b));
        let k = s.spec().anims.iter().position(|a| a.name == name).unwrap_or(0);
        let still = make(s, if only == "turn" { k } else { 0 }, 0);
        let mut row: Vec<(Frame, bool)> = still.iter().map(|f| (f.clone(), false)).chain([1, 2, 4, 7].iter().map(|&d| (still[d % still.len()].clone(), true))).collect();
        if only == "turn" { row.truncate(8); return row; }
        for f in 0..s.spec().anims[k].frames as usize { let mut q = make(s, k, f); row.push((q.swap_remove(if q.len() > 1 { 1 } else { 0 }), false)); }
        row
    });
    let all = || rows.iter().flatten().map(|f| &f.0);
    let (l, r) = (all().map(|f| f.ax).max().unwrap() + 1, all().map(|f| f.w as i32 - f.ax).max().unwrap() + 1);
    let (u, d) = (all().map(|f| f.ay).max().unwrap() + 1, all().map(|f| f.h as i32 - f.ay).max().unwrap() + 1);
    let cols = rows.iter().map(Vec::len).max().unwrap() as i32;
    let mut c = Canvas::new(((l + r) * cols) as usize, (u + d) as usize * rows.len(), DARK);
    c.fill(((l + r) * 4) as usize, 0, ((l + r) * 4) as usize, 10000, MID);
    for (j, row) in rows.iter().enumerate() { for (i, (f, k)) in row.iter().enumerate() { c.draw(f, i as i32 * (l + r) + l, j as i32 * (u + d) + u, k.then_some([0.9, 1.7, 1.1])); } }
    c.save(&dir.join(format!("{name}.png")), (1900 / c.w).clamp(1, 6));
}

/// First-person frames on the screen they are drawn for, two to a row, over a dim wall.
pub fn hands(dir: &Path, list: &[Sprite]) {
    let (w, h) = (gem_art::HAND_SCREEN.0 as usize, gem_art::HAND_SCREEN.1 as usize);
    for &s in list {
        let jobs: Vec<(usize, usize)> = s.spec().anims.iter().enumerate().flat_map(|(a, an)| (0..an.frames as usize).map(move |f| (a, f))).collect();
        let made = crate::parallel(jobs.len(), |i| make(s, jobs[i].0, jobs[i].1).swap_remove(0));
        // Only the lower two thirds of each screen, or nothing would fit.
        let (cw, ch) = (w * 3 / 4, h * 2 / 3);
        let left = matches!(s, Sprite::HandLantern | Sprite::HandShove);
        let mut c = Canvas::new(cw * 4, ch * made.len().div_ceil(4), [40, 37, 46]);
        for (i, f) in made.iter().enumerate() {
            let (x, y) = ((i % 4 * cw) as i32, (i / 4 * ch) as i32);
            let mut one = Canvas::new(cw, ch, if (i % 4 + i / 4) % 2 == 0 { [40, 37, 46] } else { [52, 48, 56] });
            one.draw(f, if left { w as i32 / 2 } else { cw as i32 - w as i32 / 2 }, ch as i32, None);
            for (j, p) in one.px.iter().enumerate() { c.px[(y as usize + j / cw) * c.w + x as usize + j % cw] = *p; }
        }
        c.save(&dir.join(format!("{}.png", s.spec().name)), 1);
    }
}

/// Surfaces as they are above and under a lamp below, for the names given.
pub fn tiles(dir: &Path, name: &str, list: &[Sprite]) {
    let made = crate::parallel(list.len(), |i| crate::surfaces::build(list[i]));
    let (cols, h) = (made.len().min(3), made[0].h);
    let mut c = Canvas::new(260 * cols, (h * 2 + 8) * made.len().div_ceil(cols), DARK);
    for (i, f) in made.iter().enumerate() { for k in 0..2 { c.draw(f, (i % cols * 260) as i32, (i / cols * (h * 2 + 8) + k * (h + 2)) as i32, (k == 1).then_some([2.6, -(h as f32) / 64. + 0.4, 1.1])); } }
    c.save(&dir.join(format!("{name}.png")), 2);
}

/// One frame of each, facing the viewer, all standing on one line at the same scale, plain and under a lamp.
pub fn stand(dir: &Path, name: &str, anim: &str, list: &[Sprite]) {
    let made = crate::parallel(list.len(), |i| { let k = list[i].spec().anims.iter().position(|a| a.name == anim).unwrap_or(0); let mut q = make(list[i], k, 0); q.swap_remove(if q.len() > 1 { 2 } else { 0 }) });
    let (up, down) = (made.iter().map(|f| f.ay).max().unwrap() + 3, made.iter().map(|f| f.h as i32 - f.ay).max().unwrap() + 3);
    let wide: i32 = made.iter().map(|f| f.w as i32 + 6).sum();
    let mut c = Canvas::new(wide as usize, (up + down) as usize * 2, DARK);
    let mut x = 3;
    for f in &made { for k in 0..2 { c.draw(f, x + f.ax, up + k * (up + down), (k == 1).then_some([1.2, 1.9, 1.6])); } x += f.w as i32 + 6; }
    // Two units tall, for scale.
    c.fill(0, up as usize - 64, 1, 64, [255, 0, 90]);
    c.save(&dir.join(format!("{name}.png")), (1900 / c.w).clamp(1, 6));
}
