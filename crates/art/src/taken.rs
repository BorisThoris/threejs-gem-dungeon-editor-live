//! How a picture is taken of a figure: every grain of its skin is put on the page where it is seen from one side, the nearest on top, in
//! the colour of its stuff and in the light of a lamp over the viewer's left shoulder. A line round it holds it together on any ground.

use crate::PPU;
use gem_matter::{Act, COVER, Figure, Part, V, plan, pose};

/// A picture by itself. (ax, ay) is where the figure's own middle on the ground lies in it.
#[derive(Clone, Default)]
pub struct Picture { pub w: u32, pub h: u32, pub ax: i32, pub ay: i32, pub rgba: Vec<u8> }

/// From where one looks: what goes to the right, up and towards the viewer on the page, and how many pixels a unit is.
#[derive(Clone, Copy)]
pub(crate) struct Eye { right: V, up: V, near: V, pub scale: f32 }
impl Eye {
    /// Everything faces x.
    pub const FRONT: Eye = Eye { right: V(0., -1., 0.), up: V(0., 0., 1.), near: V(1., 0., 0.), scale: PPU };
    pub const BACK: Eye = Eye { right: V(0., 1., 0.), up: V(0., 0., 1.), near: V(-1., 0., 0.), scale: PPU };
    /// The same, further off or nearer.
    pub const fn at(self, scale: f32) -> Eye { Eye { scale, ..self } }
    const ABOVE: Eye = Eye { right: V(0., -1., 0.), up: V(-1., 0., 0.), near: V(0., 0., 1.), scale: PPU };
    /// Across somebody who has fallen on their back or their face, and a little from above.
    pub const BESIDE: Eye = Eye { right: V(1., 0., 0.), up: V(0., -0.5, 0.866), near: V(0., 0.866, 0.5), scale: PPU };
    /// From the front and a little from above, as one looks down on what is low.
    const DOWN: Eye = Eye { right: V(0., -1., 0.), up: V(-0.33, 0., 0.94), near: V(0.94, 0., 0.33), scale: PPU };
    /// How something small is told best: what lies flat from above, and the rest from where one stands.
    pub fn of(f: Figure) -> Eye { if f == Figure::Snare { Eye::ABOVE } else { Eye::DOWN } }
}

/// One grain as it is seen: where on the page, in pixels from the anchor with y down, how near, how far it reaches, and its colour.
#[derive(Clone, Copy)]
pub(crate) struct Dot { pub x: f32, pub y: f32, pub near: f32, pub r: f32, pub rgb: [u8; 3] }

/// So many dots across a pixel are drawn, and it takes the middle of them.
const FINE: usize = 3;
/// Over the viewer's left shoulder: to the right, up, out.
const LAMP: V = V(-0.42, 0.68, 0.60);
/// How light a face is that is turned from the lamp, what the lamp adds, and what glows by itself has.
const SHADE: f32 = 0.62;
const LIGHT: f32 = 0.95;
const GLOWS: f32 = 1.25;
/// The line round it.
const LINE: [u8; 3] = [25, 18, 24];

pub(crate) fn lit(rgb: [u8; 3], n: V, glow: f32) -> [u8; 3] {
    let lamp = SHADE + LIGHT * n.dot(LAMP).max(0.);
    rgb.map(|c| (c as f32 * (lamp + (GLOWS - lamp) * glow)).min(255.) as u8)
}

/// What is used again from one picture to the next.
#[derive(Default)]
pub(crate) struct Shot { parts: Vec<Part>, pub dots: Vec<Dot>, page: Vec<(f32, [u8; 3])> }
impl Shot {
    pub fn take(&mut self, f: Figure, act: Act, t: f32, eye: Eye) -> Picture {
        self.dots.clear();
        self.look(f, act, t, eye);
        self.print(true)
    }
    /// Adds the skin of a figure as it is at that moment.
    pub fn look(&mut self, f: Figure, act: Act, t: f32, eye: Eye) {
        let p = plan(f);
        pose(f, act, t, &mut self.parts);
        let r = p.grain * COVER * 0.5 * eye.scale;
        for s in p.slots.iter().filter(|s| !s.core) {
            let part = &self.parts[s.part as usize];
            let (at, n) = (part.put(s.at), part.face(s.normal));
            let n = V(n.dot(eye.right), n.dot(eye.up), n.dot(eye.near));
            if n.2 < -0.05 && !s.thin { continue; }
            self.dots.push(Dot { x: at.dot(eye.right) * eye.scale, y: -at.dot(eye.up) * eye.scale, near: at.dot(eye.near), r: r * s.big, rgb: lit(s.rgb, n, s.glow as f32 / 255.) });
        }
    }
    /// The page with all of them on it, as large as it has to be.
    pub fn print(&mut self, line: bool) -> Picture {
        let far = |of: fn(&Dot) -> f32| self.dots.iter().map(of).fold(f32::MIN, f32::max);
        let (left, top) = (far(|d| d.r - d.x).ceil() as i32 + 1, far(|d| d.r - d.y).ceil() as i32 + 1);
        let (w, h) = ((far(|d| d.x + d.r).ceil() as i32 + 1 + left) as usize, (far(|d| d.y + d.r).ceil() as i32 + 1 + top) as usize);
        let across = w * FINE;
        self.page.clear();
        self.page.resize(across * h * FINE, (f32::MIN, [0; 3]));
        for d in &self.dots {
            let fine = FINE as f32;
            let (x, y, r) = ((d.x + left as f32) * fine - 0.5, (d.y + top as f32) * fine - 0.5, d.r * fine);
            let (x0, x1) = ((x - r).ceil().max(0.) as usize, (x + r).floor() as usize);
            for v in (y - r).ceil().max(0.) as usize..=(y + r).floor() as usize { for p in &mut self.page[v * across + x0..=v * across + x1] { if p.0 < d.near { *p = (d.near, d.rgb); } } }
        }
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h { for x in 0..w {
            let (mut n, mut sum) = (0u32, [0u32; 3]);
            for v in 0..FINE { for p in &self.page[(y * FINE + v) * across + x * FINE..][..FINE] { if p.0 > f32::MIN { n += 1; for (s, c) in sum.iter_mut().zip(p.1) { *s += c as u32; } } } }
            // A pixel is there or it is not: half a one would be fringed on another ground.
            if n as usize * 5 >= FINE * FINE * 2 { rgba[(y * w + x) * 4..][..4].copy_from_slice(&[(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, 255]); }
        } }
        if line {
            let there: Vec<bool> = rgba.as_chunks::<4>().0.iter().map(|c| c[3] > 0).collect();
            for y in 0..h { for x in 0..w {
                let i = y * w + x;
                if !there[i] && (x > 0 && there[i - 1] || x + 1 < w && there[i + 1] || y > 0 && there[i - w] || y + 1 < h && there[i + w]) { rgba[i * 4..][..4].copy_from_slice(&[LINE[0], LINE[1], LINE[2], 255]); }
            } }
        }
        cut(Picture { w: w as u32, h: h as u32, ax: left, ay: top, rgba })
    }
}
/// Only as much of it as something is drawn on.
fn cut(p: Picture) -> Picture {
    let (w, h) = (p.w as usize, p.h as usize);
    let there = |x: usize, y: usize| p.rgba[(y * w + x) * 4 + 3] > 0;
    let rows = || (0..h).filter(|&y| (0..w).any(|x| there(x, y)));
    let cols = || (0..w).filter(|&x| (0..h).any(|y| there(x, y)));
    let (Some(x0), Some(x1), Some(y0), Some(y1)) = (cols().next(), cols().next_back(), rows().next(), rows().next_back()) else { return Picture::default() };
    let rgba = (y0..=y1).flat_map(|y| p.rgba[(y * w + x0) * 4..(y * w + x1 + 1) * 4].iter().copied()).collect();
    Picture { w: (x1 - x0 + 1) as u32, h: (y1 - y0 + 1) as u32, ax: p.ax - x0 as i32, ay: p.ay - y0 as i32, rgba }
}

/// An empty one of that size, with its anchor there.
pub(crate) fn room((w, h, ax, ay): (u32, u32, i32, i32)) -> Picture { Picture { w, h, ax, ay, rgba: vec![0; (w * h * 4) as usize] } }
/// One with its feet at the anchor of such a room. What does not go into that is left out.
pub(crate) fn within(size: (u32, u32, i32, i32), p: &Picture) -> Picture {
    let mut to = room(size);
    for (i, c) in p.rgba.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i as i32 % p.w as i32 - p.ax + to.ax, i as i32 / p.w as i32 - p.ay + to.ay);
        if (0..to.w as i32).contains(&x) && (0..to.h as i32).contains(&y) { to.rgba[(y * to.w as i32 + x) as usize * 4..][..4].copy_from_slice(c); }
    }
    to
}

/// One thing by itself, so many pixels high or wide at the most: for the program's own icon.
pub fn alone(f: Figure, side: u32) -> Picture {
    let mut shot = Shot::default();
    let size = plan(f).size;
    shot.take(f, Act::Idle, 0., Eye::FRONT.at((side - 4) as f32 / size.0.max(size.1)))
}
